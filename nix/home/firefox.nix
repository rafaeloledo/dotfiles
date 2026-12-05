{ config, ... }:

{
  # Mirrors `linux/apps/firefox/{policies.json,user.js,chrome/userChrome.css}`
  programs.firefox = {
    enable = true;
    configPath = "${config.xdg.configHome}/mozilla/firefox";

    # Replaces `just archlinux-adblocker` (`/etc/firefox/policies/policies.json`)
    policies = {
      ExtensionSettings = {
        "adblockultimate@adblockultimate.net" = {
          installation_mode = "force_installed";
          install_url = "https://addons.mozilla.org/firefox/downloads/latest/adblocker-ultimate/latest.xpi";
          default_area = "navbar";
          private_browsing = true;
        };
      };
      ExtensionUpdate = true;
      DisableAppUpdate = false;
    };

    profiles.default = {
      id = 0;
      isDefault = true;

      # Mirrors `linux/apps/firefox/user.js`
      settings = {
        "ui.key.menuAccessKeyFocuses" = false;
        "browser.urlbar.showSearchSuggestionsFirst" = false;

        # Force dark mode for both Firefox chrome and web content
        "browser.theme.toolbar-theme" = 0;
        "browser.theme.content-theme" = 0;
        "layout.css.prefers-color-scheme.content-override" = 0;

        # Hide "Recent activity" / Pocket / Firefox View
        "browser.newtabpage.activity-stream.feeds.section.highlights" = false;
        "browser.newtabpage.activity-stream.feeds.sections.topstories" = false;
        "browser.tabs.firefox-view" = false;

        # Enable userChrome.css customizations
        "toolkit.legacyUserProfileCustomizations.stylesheets" = true;
      };

      # Mirrors `linux/apps/firefox/chrome/userChrome.css`
      userChrome = ''
        #firefox-view-button { display: none !important; }
      '';
    };
  };
}
