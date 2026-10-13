# Cursio: zsh reads this .zshenv because Cursio pointed ZDOTDIR at the folder it is in. It puts ZDOTDIR back as the person
# had it (so that every file zsh reads after this one, and every shell this one starts, is the person's own), reads their
# .zshenv, and then, in a shell that is typed at, loads the integration. Nothing of the person's is edited.
if [[ -n "${CURSIO_USER_ZDOTDIR+set}" ]]; then
  ZDOTDIR="$CURSIO_USER_ZDOTDIR"
  builtin unset CURSIO_USER_ZDOTDIR
else
  builtin unset ZDOTDIR
fi
if [[ -r "${ZDOTDIR:-$HOME}/.zshenv" ]]; then
  builtin source -- "${ZDOTDIR:-$HOME}/.zshenv"
fi
if [[ -o interactive && -r "${CURSIO_SHELL_INTEGRATION_DIR-}/zsh/cursio-integration.zsh" ]]; then
  builtin source -- "$CURSIO_SHELL_INTEGRATION_DIR/zsh/cursio-integration.zsh"
fi
