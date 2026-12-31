// Connects VS Code's debugger to MacPCE: macpce-mcp, inside the app,
// is the debug adapter. With --attach it opens the app, and debugs the console
// in its window.

const vscode = require("vscode");
const { execFile } = require("child_process");
const fs = require("fs");
const path = require("path");

const bundleID = "com.accidentalfish.macpce";

function findServer() {
  const set = vscode.workspace.getConfiguration("macpce").get("server");
  if (set) return Promise.resolve(set);
  if (process.platform === "linux") {
    const places = [path.join(process.env.HOME || "", ".local/bin"), ...(process.env.PATH || "").split(path.delimiter), "/usr/bin"];
    const found = places.map((p) => path.join(p, "macpce-mcp")).find((p) => fs.existsSync(p));
    return found ? Promise.resolve(found) : Promise.reject(new Error("MacPCE isn't installed. Install it, or set the server setting to where macpce-mcp is."));
  }
  return new Promise((resolve, reject) => {
    execFile("mdfind", [`kMDItemCFBundleIdentifier == "${bundleID}"`], (error, out) => {
      const apps = ["/Applications/MacPCE.app", ...(out || "").split("\n").filter(Boolean)];
      const found = apps.map((a) => path.join(a, "Contents/MacOS/macpce-mcp")).find((p) => fs.existsSync(p));
      if (found) resolve(found);
      else reject(new Error("MacPCE isn't installed. Put it in Applications, or set macpce.server to where macpce-mcp is."));
    });
  });
}

function activate(context) {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("macpce", {
      async createDebugAdapterDescriptor(session) {
        const hidden = session.configuration.request === "launch" && session.configuration.window === false;
        return new vscode.DebugAdapterExecutable(await findServer(), hidden ? ["--dap"] : ["--dap", "--attach"]);
      },
    }),
    vscode.debug.registerDebugConfigurationProvider("macpce", {
      resolveDebugConfiguration(folder, config) {
        // F5 with no launch.json, on HuC6280 source.
        const file = vscode.window.activeTextEditor && vscode.window.activeTextEditor.document.fileName;
        if (!config.type && !config.request && file && /\.(asm|s)$/i.test(file)) {
          return { type: "macpce", request: "launch", name: "Run on MacPCE", program: file };
        }
        return config;
      },
    })
  );
}

module.exports = { activate, deactivate() {} };
