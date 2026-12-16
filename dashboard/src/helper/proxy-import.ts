import { getUrlFromBackend } from "./utils";
import { activeBackend } from "@/store/setup";

export type ImportedProxy = Record<string, unknown> & {
  name: string;
  type: string;
};

const decodeBase64 = (value: string) => {
  const normalized = value
    .replace(/-/g, "+")
    .replace(/_/g, "/")
    .padEnd(Math.ceil(value.length / 4) * 4, "=");
  const binary = atob(normalized);
  return Uint8Array.from(binary, (char) => char.charCodeAt(0));
};

const decodeText = (value: string) =>
  new TextDecoder().decode(decodeBase64(value));

const parseQuery = (url: URL) => Object.fromEntries(url.searchParams.entries());

const safeName = (name: string, fallback: string) => {
  const value = name.trim() || fallback;
  return value.length > 96 ? value.slice(0, 96) : value;
};

const parseVless = (raw: string, index: number): ImportedProxy => {
  const url = new URL(raw);
  const query = parseQuery(url);
  const network = query.type || "tcp";
  const proxy: ImportedProxy = {
    name: safeName(decodeURIComponent(url.hash.slice(1)), `Imported-${index}`),
    type: "vless",
    server: url.hostname,
    port: Number(url.port || 443),
    uuid: decodeURIComponent(url.username),
    udp: true,
    tls: query.security === "tls" || query.security === "reality",
    network,
  };

  if (query.sni) proxy.servername = query.sni;
  if (query.flow) proxy.flow = query.flow;
  if (query.fp) proxy["client-fingerprint"] = query.fp;
  if (query.security === "reality") {
    proxy["reality-opts"] = {
      "public-key": query.pbk,
      "short-id": query.sid || "",
    };
  }
  if (query.alpn) proxy.alpn = query.alpn.split(",");
  if (network === "ws") {
    proxy["ws-opts"] = {
      path: query.path ? decodeURIComponent(query.path) : "/",
      headers: query.host ? { Host: query.host } : {},
    };
  } else if (network === "grpc") {
    proxy["grpc-opts"] = {
      "grpc-service-name": query.serviceName || query.serviceName || "",
    };
  } else if (network === "xhttp") {
    const xhttp: Record<string, unknown> = {
      path: query.path ? decodeURIComponent(query.path) : "/",
      host: query.host || url.hostname,
      mode: query.mode || "auto",
    };
    if (query.extra) {
      try {
        const extra = JSON.parse(decodeURIComponent(query.extra)) as {
          xmux?: { maxConcurrency?: number | string };
        };
        if (extra.xmux?.maxConcurrency !== undefined) {
          xhttp["reuse-settings"] = {
            "max-concurrency": extra.xmux.maxConcurrency,
          };
        }
      } catch {
        // Keep the valid XHTTP transport fields when optional extra data is malformed.
      }
    }
    proxy["xhttp-opts"] = xhttp;
  }
  return proxy;
};

const parseVmess = (raw: string, index: number): ImportedProxy => {
  const data = JSON.parse(decodeText(raw.slice("vmess://".length))) as Record<
    string,
    string
  >;
  const network = data.net || "tcp";
  const proxy: ImportedProxy = {
    name: safeName(data.ps, `Imported-${index}`),
    type: "vmess",
    server: data.add,
    port: Number(data.port || 443),
    uuid: data.id,
    alterId: Number(data.aid || 0),
    cipher: data.scy || "auto",
    udp: true,
    tls: data.tls === "tls",
    network,
  };
  if (data.sni) proxy.servername = data.sni;
  if (network === "ws") {
    proxy["ws-opts"] = {
      path: data.path || "/",
      headers: data.host ? { Host: data.host } : {},
    };
  }
  return proxy;
};

const parseTrojan = (raw: string, index: number): ImportedProxy => {
  const url = new URL(raw);
  const query = parseQuery(url);
  const proxy: ImportedProxy = {
    name: safeName(decodeURIComponent(url.hash.slice(1)), `Imported-${index}`),
    type: "trojan",
    server: url.hostname,
    port: Number(url.port || 443),
    password: decodeURIComponent(url.username || url.pathname.slice(1)),
    udp: true,
    tls: true,
  };
  if (query.sni) proxy.sni = query.sni;
  return proxy;
};

const parseSs = (raw: string, index: number): ImportedProxy => {
  const url = new URL(raw);
  let userInfo = url.username
    ? `${decodeURIComponent(url.username)}:${decodeURIComponent(url.password)}`
    : "";
  let address = `${url.hostname}:${url.port}`;
  if (
    (!url.port || !url.hostname.includes(".")) &&
    !raw.slice("ss://".length).split("#")[0].includes("@")
  ) {
    const decoded = decodeText(raw.slice("ss://".length).split("#")[0]);
    const split = decoded.lastIndexOf("@");
    if (split < 0) throw new Error("Invalid Shadowsocks link");
    userInfo = decoded.slice(0, split);
    address = decoded.slice(split + 1);
  }
  const separator = userInfo.indexOf(":");
  if (separator < 1) throw new Error("Invalid Shadowsocks credentials");
  const [server, portText] = address.startsWith("[")
    ? address.match(/^\[([^\]]+)\]:(\d+)$/)?.slice(1) || []
    : address.split(":");
  if (!server || !portText) throw new Error("Invalid Shadowsocks address");
  return {
    name: safeName(decodeURIComponent(url.hash.slice(1)), `Imported-${index}`),
    type: "ss",
    server,
    port: Number(portText),
    cipher: userInfo.slice(0, separator),
    password: userInfo.slice(separator + 1),
    udp: true,
  };
};

const parseSocks = (raw: string, index: number): ImportedProxy => {
  const url = new URL(raw);
  return {
    name: safeName(decodeURIComponent(url.hash.slice(1)), `Imported-${index}`),
    type: url.protocol === "socks5:" ? "socks5" : "http",
    server: url.hostname,
    port: Number(url.port || (url.protocol === "socks5:" ? 1080 : 8080)),
    ...(url.username ? { username: decodeURIComponent(url.username) } : {}),
    ...(url.password ? { password: decodeURIComponent(url.password) } : {}),
    udp: url.protocol === "socks5:",
  };
};

export const parseProxyLinks = (input: string): ImportedProxy[] => {
  const links = input
    .split(/[\r\n\s]+/)
    .map((value) => value.trim())
    .filter(Boolean);
  const proxies: ImportedProxy[] = [];
  for (const [index, link] of links.entries()) {
    try {
      const lower = link.toLowerCase();
      if (lower.startsWith("vless://"))
        proxies.push(parseVless(link, index + 1));
      else if (lower.startsWith("vmess://"))
        proxies.push(parseVmess(link, index + 1));
      else if (lower.startsWith("trojan://"))
        proxies.push(parseTrojan(link, index + 1));
      else if (lower.startsWith("ss://"))
        proxies.push(parseSs(link, index + 1));
      else if (lower.startsWith("socks5://") || lower.startsWith("http://"))
        proxies.push(parseSocks(link, index + 1));
    } catch {
      // Invalid lines are reported by the caller through the count of parsed nodes.
    }
  }
  if (!proxies.length) {
    try {
      const decoded = decodeText(input.replace(/\s+/g, ""));
      if (decoded !== input) return parseProxyLinks(decoded);
    } catch {
      // Keep the user-facing error below for unsupported content.
    }
    throw new Error("No supported V2Ray links were found");
  }
  return proxies;
};

const yamlScalar = (value: unknown) => {
  if (value === null || value === undefined) return "null";
  if (typeof value === "boolean" || typeof value === "number")
    return String(value);
  return JSON.stringify(String(value));
};

const writeYaml = (value: unknown, indent = 0): string[] => {
  const pad = " ".repeat(indent);
  if (Array.isArray(value)) {
    return value.flatMap((item) => {
      if (item && typeof item === "object") {
        const lines = writeYaml(item, indent + 2);
        return [`${pad}- ${lines[0].trimStart()}`, ...lines.slice(1)];
      }
      return [`${pad}- ${yamlScalar(item)}`];
    });
  }
  if (value && typeof value === "object") {
    return Object.entries(value as Record<string, unknown>).flatMap(
      ([key, item]) => {
        if (item && typeof item === "object")
          return [`${pad}${key}:`, ...writeYaml(item, indent + 2)];
        return [`${pad}${key}: ${yamlScalar(item)}`];
      },
    );
  }
  return [`${pad}${yamlScalar(value)}`];
};

export const serializeProxyProvider = (proxies: ImportedProxy[]) =>
  `${writeYaml({ proxies }).join("\n")}\n`;

export const isClashConfig = (value: string) =>
  /(^|\n)\s*(proxies|proxy-providers|proxy-groups|rules)\s*:/m.test(value);

export const writeImportedProvider = async (payload: string) => {
  const backend = activeBackend.value;
  if (!backend) throw new Error("No active backend");
  const url = new URL(getUrlFromBackend(backend));
  url.port = "9091";
  url.pathname = "/provider";
  url.search = "";
  const response = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "text/yaml" },
    body: payload,
  });
  if (!response.ok) throw new Error(`Import server HTTP ${response.status}`);
};

export const readImportedProvider = async () => {
  const backend = activeBackend.value;
  if (!backend) throw new Error("No active backend");
  const url = new URL(getUrlFromBackend(backend));
  url.port = "9091";
  url.pathname = "/provider";
  url.search = "";
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Import server HTTP ${response.status}`);
  return response.text();
};
