use zed_extension_api::{self as zed, settings::LspSettings};

struct YaPlusPlus;

impl zed::Extension for YaPlusPlus {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let binary = LspSettings::for_worktree(id.as_ref(), worktree)?.binary;
        let command = binary
            .as_ref()
            .and_then(|b| b.path.clone())
            .or_else(|| worktree.which("ya++"))
            .or_else(|| worktree.which("ya++.exe"))
            .or_else(|| worktree.which("yaplusplus"))
            .ok_or("Ya++ not found. Add ya++ to PATH or set lsp.yaplusplus.binary.path.")?;
        Ok(zed::Command {
            command,
            args: binary
                .and_then(|b| b.arguments)
                .unwrap_or_else(|| vec!["lsp".into()]),
            env: Default::default(),
        })
    }
}

zed::register_extension!(YaPlusPlus);
