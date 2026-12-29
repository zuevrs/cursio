local wezterm = require 'wezterm'
local act = wezterm.action
local config = wezterm.config_builder()
config.leader = { key = 'a', mods = 'CTRL', timeout_milliseconds = 1000 }
config.keys = {
  { key = 't', mods = 'CMD', action = act.SpawnTab 'CurrentPaneDomain' },
  { key = 'w', mods = 'CMD', action = act.CloseCurrentTab { confirm = true } },
  { key = 'LeftArrow', mods = 'CMD|ALT', action = act.ActivatePaneDirection 'Left' },
  { key = '1', mods = 'CMD', action = act.ActivateTab(0) },
  { key = 'f', mods = 'CMD|CTRL', action = act.ToggleFullScreen },
  { key = '|', mods = 'LEADER|SHIFT', action = act.SplitHorizontal { domain = 'CurrentPaneDomain' } },
  { key = '-', mods = 'LEADER', action = act.SplitVertical { domain = 'CurrentPaneDomain' } },
  { key = 'z', mods = 'LEADER', action = act.TogglePaneZoomState },
  { key = 'T', mods = 'CTRL', action = act.SpawnTab 'CurrentPaneDomain' },
  { key = 'k', mods = 'CMD', action = act.Multiple { act.ClearScrollback 'ScrollbackAndViewport', act.SendKey { key = 'L', mods = 'CTRL' } } },
  { key = 'q', mods = 'CMD', action = wezterm.action_callback(function(window, pane) end) },
  { key = 'p', mods = 'CMD|SHIFT', action = act.DisableDefaultAssignment },
  -- { key = 'y', mods = 'CMD', action = act.CloseCurrentTab { confirm = false } },
}
table.insert(config.keys, { key = 'n', mods = 'CMD', action = act.SpawnWindow })
if wezterm.target_triple:find('linux') then
  table.insert(config.keys, { key = 'v', mods = 'CTRL|SHIFT', action = act.PasteFrom 'Clipboard' })
end
return config
