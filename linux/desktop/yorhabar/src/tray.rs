use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, GestureClick, Image, Orientation};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_IFACE: &str = "org.kde.StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";

const WATCHER_XML: &str = r#"
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem">
      <arg name="service" type="s" direction="in"/>
    </method>
    <method name="RegisterStatusNotifierHost">
      <arg name="service" type="s" direction="in"/>
    </method>
    <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <signal name="StatusNotifierItemRegistered">
      <arg name="service" type="s"/>
    </signal>
    <signal name="StatusNotifierItemUnregistered">
      <arg name="service" type="s"/>
    </signal>
  </interface>
</node>
"#;

#[derive(Debug, Clone)]
pub struct TrayEntry {
    pub service: String,
    pub path: String,
    pub title: String,
    pub icon_name: String,
    pub icon_theme_path: String,
    pub pixmap: Option<PixmapData>,
}

#[derive(Debug, Clone)]
pub struct PixmapData {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

pub struct TrayManager {
    conn: Option<gio::DBusConnection>,
    items: Rc<RefCell<BTreeMap<String, TrayEntry>>>,
    containers: Rc<RefCell<Vec<(GtkBox, i32)>>>,
    _owner_id: Option<gio::OwnerId>,
    _reg_id: Option<gio::RegistrationId>,
    _sub_id: Option<gio::SignalSubscriptionId>,
}

impl TrayManager {
    pub fn start() -> Rc<RefCell<Self>> {
        let items: Rc<RefCell<BTreeMap<String, TrayEntry>>> = Rc::new(RefCell::new(BTreeMap::new()));
        let containers: Rc<RefCell<Vec<(GtkBox, i32)>>> = Rc::new(RefCell::new(Vec::new()));

        let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok();

        let mgr = Rc::new(RefCell::new(Self {
            conn: conn.clone(),
            items: items.clone(),
            containers: containers.clone(),
            _owner_id: None,
            _reg_id: None,
            _sub_id: None,
        }));

        let Some(conn) = conn else {
            return mgr;
        };

        // Register StatusNotifierWatcher object on the session bus.
        if let Ok(node_info) = gio::DBusNodeInfo::for_xml(WATCHER_XML) {
            if let Some(iface_info) = node_info.lookup_interface(WATCHER_IFACE) {
                let items_m = items.clone();
                let containers_m = containers.clone();
                let conn_m = conn.clone();

                let items_prop = items.clone();

                let reg_id = conn
                    .register_object(WATCHER_PATH, &iface_info)
                    .method_call(move |conn, sender, _obj, _iface, method, params, invocation| {
                        match method {
                            "RegisterStatusNotifierItem" => {
                                let arg: String = params
                                    .child_value(0)
                                    .str()
                                    .unwrap_or("")
                                    .to_string();
                                let (service, path) = if arg.starts_with('/') {
                                    (sender.unwrap_or("").to_string(), arg)
                                } else {
                                    (arg, "/StatusNotifierItem".to_string())
                                };

                                if !service.is_empty() {
                                    let id = format!("{service}{path}");
                                    let entry = fetch_item(&conn_m, &service, &path);
                                    items_m.borrow_mut().insert(id.clone(), entry);
                                    let _ = conn.emit_signal(
                                        None,
                                        WATCHER_PATH,
                                        WATCHER_IFACE,
                                        "StatusNotifierItemRegistered",
                                        Some(&(&id,).to_variant()),
                                    );
                                    rebuild_all_containers(&conn_m, &items_m, &containers_m);
                                }
                                invocation.return_value(None);
                            }
                            "RegisterStatusNotifierHost" => {
                                invocation.return_value(None);
                            }
                            _ => {
                                invocation.return_error(
                                    gio::DBusError::UnknownMethod,
                                    "unknown method",
                                );
                            }
                        }
                    })
                    .property(move |_conn, _sender, _obj, _iface, prop| match prop {
                        "RegisteredStatusNotifierItems" => {
                            let list: Vec<String> = items_prop.borrow().keys().cloned().collect();
                            list.to_variant()
                        }
                        "IsStatusNotifierHostRegistered" => true.to_variant(),
                        "ProtocolVersion" => 0i32.to_variant(),
                        _ => "".to_variant(),
                    })
                    .build()
                    .ok();

                mgr.borrow_mut()._reg_id = reg_id;
            }
        }

        // Own org.kde.StatusNotifierWatcher on the session bus.
        let owner_id = gio::bus_own_name_on_connection(
            &conn,
            WATCHER_NAME,
            gio::BusNameOwnerFlags::REPLACE | gio::BusNameOwnerFlags::ALLOW_REPLACEMENT,
            |_conn, _name| {},
            |_conn, _name| {},
        );
        mgr.borrow_mut()._owner_id = Some(owner_id);

        // Watch NameOwnerChanged to prune exited tray clients cleanly.
        let items_watch = items.clone();
        let containers_watch = containers.clone();
        let conn_watch = conn.clone();
        #[allow(deprecated)]
        let sub_id = conn.signal_subscribe(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            Some("/org/freedesktop/DBus"),
            None,
            gio::DBusSignalFlags::NONE,
            move |_conn, _sender, _path, _iface, _signal, params| {
                let name = params.child_value(0).str().unwrap_or("").to_string();
                let new_owner = params.child_value(2).str().unwrap_or("").to_string();
                if new_owner.is_empty() && !name.is_empty() {
                    let removed: Vec<String> = {
                        let mut map = items_watch.borrow_mut();
                        let keys: Vec<String> = map
                            .iter()
                            .filter(|(_, v)| v.service == name)
                            .map(|(k, _)| k.clone())
                            .collect();
                        for k in &keys {
                            map.remove(k);
                        }
                        keys
                    };
                    if !removed.is_empty() {
                        for id in removed {
                            let _ = conn_watch.emit_signal(
                                None,
                                WATCHER_PATH,
                                WATCHER_IFACE,
                                "StatusNotifierItemUnregistered",
                                Some(&(&id,).to_variant()),
                            );
                        }
                        rebuild_all_containers(&conn_watch, &items_watch, &containers_watch);
                    }
                }
            },
        );
        mgr.borrow_mut()._sub_id = Some(sub_id);

        // Also register as a host name so Ayatana / libappindicator apps announce themselves.
        let host_name = format!("org.kde.StatusNotifierHost-{}-0", std::process::id());
        let _ = gio::bus_own_name_on_connection(
            &conn,
            &host_name,
            gio::BusNameOwnerFlags::NONE,
            |_, _| {},
            |_, _| {},
        );

        mgr
    }

    /// Create a GTK Box widget representing the live system tray for a bar window.
    pub fn create_widget(&self, icon_size: i32, spacing: i32) -> GtkBox {
        let bx = GtkBox::new(Orientation::Horizontal, spacing);
        bx.add_css_class("mod-tray");
        bx.set_visible(false);

        self.containers.borrow_mut().push((bx.clone(), icon_size));
        if let Some(conn) = &self.conn {
            rebuild_container(conn, &self.items.borrow(), &bx, icon_size);
        }
        bx
    }

    pub fn clear_containers(&self) {
        self.containers.borrow_mut().clear();
    }
}

fn fetch_item(conn: &gio::DBusConnection, service: &str, path: &str) -> TrayEntry {
    let title = get_prop_string(conn, service, path, "Title")
        .filter(|s| !s.is_empty())
        .or_else(|| get_prop_string(conn, service, path, "Id"))
        .unwrap_or_else(|| service.to_string());
    let icon_name = get_prop_string(conn, service, path, "IconName").unwrap_or_default();
    let icon_theme_path = get_prop_string(conn, service, path, "IconThemePath").unwrap_or_default();
    let pixmap = get_icon_pixmap(conn, service, path);

    TrayEntry {
        service: service.to_string(),
        path: path.to_string(),
        title,
        icon_name,
        icon_theme_path,
        pixmap,
    }
}

fn get_prop_variant(
    conn: &gio::DBusConnection,
    service: &str,
    path: &str,
    prop: &str,
) -> Option<glib::Variant> {
    let reply = conn
        .call_sync(
            Some(service),
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(ITEM_IFACE, prop).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            300,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let outer = reply.child_value(0);
    outer.as_variant()
}

fn get_prop_string(conn: &gio::DBusConnection, service: &str, path: &str, prop: &str) -> Option<String> {
    get_prop_variant(conn, service, path, prop)?.str().map(str::to_string)
}

fn get_icon_pixmap(conn: &gio::DBusConnection, service: &str, path: &str) -> Option<PixmapData> {
    let v = get_prop_variant(conn, service, path, "IconPixmap")?;
    let n = v.n_children();
    if n == 0 {
        return None;
    }
    // Pick largest pixmap entry (iiay)
    let mut best: Option<PixmapData> = None;
    for i in 0..n {
        let entry = v.child_value(i);
        let w = entry.child_value(0).get::<i32>()?;
        let h = entry.child_value(1).get::<i32>()?;
        let bytes_var = entry.child_value(2);
        let raw = bytes_var.fixed_array::<u8>().ok()?;
        if w <= 0 || h <= 0 || raw.len() != (w * h * 4) as usize {
            continue;
        }
        if best.as_ref().map(|b| w > b.width).unwrap_or(true) {
            // Convert network-order ARGB32 -> RGBA8
            let mut rgba = vec![0u8; raw.len()];
            for (dst, src) in rgba.chunks_exact_mut(4).zip(raw.chunks_exact(4)) {
                dst[0] = src[1];
                dst[1] = src[2];
                dst[2] = src[3];
                dst[3] = src[0];
            }
            best = Some(PixmapData {
                width: w,
                height: h,
                rgba,
            });
        }
    }
    best
}

fn rebuild_all_containers(
    conn: &gio::DBusConnection,
    items: &Rc<RefCell<BTreeMap<String, TrayEntry>>>,
    containers: &Rc<RefCell<Vec<(GtkBox, i32)>>>,
) {
    let map = items.borrow();
    containers.borrow_mut().retain(|(bx, _)| bx.parent().is_some());
    for (bx, icon_size) in containers.borrow().iter() {
        rebuild_container(conn, &map, bx, *icon_size);
    }
}

fn rebuild_container(
    conn: &gio::DBusConnection,
    items: &BTreeMap<String, TrayEntry>,
    bx: &GtkBox,
    icon_size: i32,
) {
    while let Some(child) = bx.first_child() {
        bx.remove(&child);
    }

    bx.set_visible(!items.is_empty());

    for entry in items.values() {
        let btn = Button::new();
        btn.add_css_class("tray-item");
        btn.set_has_frame(false);
        btn.set_tooltip_text(Some(&entry.title));

        let img = build_icon_image(entry, icon_size);
        btn.set_child(Some(&img));

        // Left-click -> Activate
        {
            let conn = conn.clone();
            let service = entry.service.clone();
            let path = entry.path.clone();
            btn.connect_clicked(move |_| {
                let _ = conn.call(
                    Some(&service),
                    &path,
                    ITEM_IFACE,
                    "Activate",
                    Some(&(0i32, 0i32).to_variant()),
                    None,
                    gio::DBusCallFlags::NONE,
                    500,
                    gio::Cancellable::NONE,
                    |_| {},
                );
            });
        }

        // Right-click -> ContextMenu, Middle-click -> SecondaryActivate
        {
            let gesture = GestureClick::builder().button(0).build();
            let conn = conn.clone();
            let service = entry.service.clone();
            let path = entry.path.clone();
            gesture.connect_pressed(move |g, _, _, _| {
                let method = match g.current_button() {
                    2 => "SecondaryActivate",
                    3 => "ContextMenu",
                    _ => return,
                };
                let _ = conn.call(
                    Some(&service),
                    &path,
                    ITEM_IFACE,
                    method,
                    Some(&(0i32, 0i32).to_variant()),
                    None,
                    gio::DBusCallFlags::NONE,
                    500,
                    gio::Cancellable::NONE,
                    |_| {},
                );
            });
            btn.add_controller(gesture);
        }

        bx.append(&btn);
    }
}

fn build_icon_image(entry: &TrayEntry, icon_size: i32) -> Image {
    // 1. Direct file path icon
    if !entry.icon_name.is_empty() && Path::new(&entry.icon_name).is_file() {
        let img = Image::from_file(&entry.icon_name);
        img.set_pixel_size(icon_size);
        return img;
    }

    // 2. Custom icon theme path lookup
    if !entry.icon_name.is_empty() && !entry.icon_theme_path.is_empty() {
        for ext in ["svg", "png", "xpm"] {
            let p = Path::new(&entry.icon_theme_path).join(format!("{}.{ext}", entry.icon_name));
            if p.is_file() {
                let img = Image::from_file(&p);
                img.set_pixel_size(icon_size);
                return img;
            }
        }
    }

    // 3. Raw ARGB->RGBA IconPixmap
    if let Some(pix) = &entry.pixmap {
        let bytes = glib::Bytes::from(&pix.rgba);
        let tex = gdk::MemoryTexture::new(
            pix.width,
            pix.height,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            (pix.width * 4) as usize,
        );
        let img = Image::from_paintable(Some(&tex));
        img.set_pixel_size(icon_size);
        return img;
    }

    // 4. Standard freedesktop icon theme name
    let name = if entry.icon_name.is_empty() {
        "application-x-executable"
    } else {
        &entry.icon_name
    };
    let img = Image::from_icon_name(name);
    img.set_pixel_size(icon_size);
    img
}
