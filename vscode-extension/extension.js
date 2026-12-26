const { RelativePattern, TabInputText, Uri, window, workspace } = require("vscode");

function activate({ extensionUri, subscriptions }) {
  const folder = workspace.getWorkspaceFolder(extensionUri);

  async function closeExercise(closeFile) {
    if (!workspace.getConfiguration("rustlings").get("closeExercises")) return;

    const path = new TextDecoder().decode(await workspace.fs.readFile(closeFile));
    const uri = Uri.joinPath(folder.uri, path).toString();
    const tabs = window.tabGroups.all
      .flatMap((group) => group.tabs)
      .filter(
        ({ input, isDirty, isPinned }) =>
          input instanceof TabInputText && input.uri.toString() === uri && !isDirty && !isPinned,
      );
    await window.tabGroups.close(tabs, true);
  }

  const watcher = workspace.createFileSystemWatcher(
    new RelativePattern(extensionUri, "close.txt"),
  );
  watcher.onDidCreate(closeExercise);
  watcher.onDidChange(closeExercise);
  subscriptions.push(watcher);
}

module.exports = { activate };
