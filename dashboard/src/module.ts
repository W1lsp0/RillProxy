type Profile = Record<string, string>;
export let localProfile: Profile | null = null;
const bridge = (
  window as unknown as {
    ksu?: {
      exec: (command: string, options: string, callback: string) => void;
    };
  }
).ksu;
let seq = 0;

export async function run(command: string): Promise<string> {
  if (!bridge?.exec) throw Error("请在模块管理器中使用");
  if (
    !/^(profile|options|apps|hotspot (?:status|on|off)|start|stop|restart|apply [0-9a-f]+|filter (?:white|black)list(?: [a-zA-Z0-9_.:]+)*)$/.test(
      command,
    )
  )
    throw Error("无效的操作");
  return new Promise((resolve, reject) => {
    const callback = "rp_callback_" + ++seq;
    function clear() {
      clearTimeout(timeout);
      Reflect.deleteProperty(window, callback);
    }
    const timeout = setTimeout(
      () => {
        clear();
        reject(Error("操作超时，请重新打开模块检查状态"));
      },
      command === "profile" ? 6000 : command.startsWith("hotspot ") ? 25000 : 90000,
    );
    Reflect.set(window, callback, (code: number, out: string, err: string) => {
      clear();
      if (+code === 0) resolve(out);
      else reject(Error((err || out || "模块操作失败").trim().slice(-250)));
    });
    try {
      bridge.exec(
        "/data/adb/rillproxy/scripts/rillproxy.control " + command,
        "{}",
        callback,
      );
    } catch (e) {
      clear();
      reject(e);
    }
  });
}
export async function detectModule() {
  if (!bridge?.exec) return;
  try {
    const profile = await run("profile");
    localProfile = Object.fromEntries(
      profile
        .trim()
        .split(/\r?\n/)
        .map((s) => s.split("=")),
    );
    if (!localStorage.getItem("config/language"))
      localStorage.setItem("config/language", "zh-CN");
  } catch {
    localProfile = {
      pid: "0",
      error: "读取服务状态失败，请检查模块安装和 settings.ini",
    };
  }
}

export function encode(value: unknown) {
  return Array.from(new TextEncoder().encode(JSON.stringify(value)), (x) =>
    x.toString(16).padStart(2, "0"),
  ).join("");
}
