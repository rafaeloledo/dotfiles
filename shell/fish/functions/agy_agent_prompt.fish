function agy_agent_prompt --description "Insert agy-agent prompt template"
    commandline --replace 'agy --dangerously-skip-permissions -p ""'
    commandline --cursor (math (commandline | string length) - 1)
end

