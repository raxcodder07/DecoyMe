const { spawn } = require("node:child_process");
const path = require("node:path");

const cli = path.resolve(__dirname, "../node_modules/@tauri-apps/cli/tauri.js");
const env = { ...process.env };

// Wayland clients cannot request absolute window coordinates. Use XWayland
// under Linux so the notch can honor its top-center position.
if (process.platform === "linux") {
  env.GDK_BACKEND = "x11";
}

const child = spawn(process.execPath, [cli, ...process.argv.slice(2)], {
  env,
  stdio: "inherit",
});

child.on("exit", (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  else process.exit(code ?? 1);
});
