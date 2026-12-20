//! How the window that is open reads the settings file when something other than its own poll says that the file may have changed: an import that was written or taken back, and the folder of looks
//! that was heard to change. The poll (`Shell::config_file_read`) takes the file up when it reads whole, and when it does not it says what is wrong with it and the settings in use stay. These look
//! at the same file, so they read it by the same rule. The defaults that the start makes of a file that it cannot read are no settings for a window that is open: a person's edit that is half done
//! (made between an undo that stopped and the same undo said again, say) is theirs to finish, and the window keeps what it has until they have.

use super::*;

/// What the text of the settings file says, as the poll takes it up: the settings, or in a line what is wrong with the file, which leaves the settings in use as they are. `read` is what the read of the
/// file gave, and `installed` the families of fonts that this computer has.
pub(super) fn read_settings(read: std::io::Result<String>, installed: &[String]) -> Result<Config, String> {
    let text = read.map_err(|error| tr_f!("cannot read config.toml: {}; the settings in use stay", crate::io_words::why(&error)))?;
    let settings = Config::parse(&text).map_err(|error| {
        let at = Config::mistake_in(&text, &error);
        tr_f!("config.toml has a mistake at {at}; the settings in use stay", at = at)
    })?;
    Ok(dressed(settings, installed))
}

/// The settings file as it is now, read for a window that is open. A file that is not there is the defaults, and says so without a word: an undo that takes the file away again (a person who had none
/// before the import) means just that. A file that is there is read as the poll reads it (`read_settings`).
pub(super) fn settings_file_now(installed: &[String]) -> Result<Config, String> {
    match crate::os_fs::read_text(&crate::config::config_path()) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(dressed(Config::default(), installed)),
        read => read_settings(read, installed),
    }
}

/// The settings with what the environment says over them and the font that this computer has for the family that the file leaves unnamed: what the window puts on.
fn dressed(mut settings: Config, installed: &[String]) -> Config {
    crate::app::apply_environment(&mut settings);
    settings.font.settle_for(installed);
    settings
}
