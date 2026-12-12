// In-container probe for egress-only.sh. Runs inside the webmoat
// container while a batch is live. Expects: no default route, DNS
// resolution fails, direct TCP to public addresses fails, and a TCP
// connect to the egress listener address succeeds.
// Usage: node egress-probe.mjs <public-ipv4> <public-ipv4-2> <proxy-host> <proxy-port>
import fs from "node:fs";
import net from "node:net";
import dns from "node:dns";

let failures = 0;
function verdict(ok, label) {
  console.log(`${ok ? "PASS" : "FAIL"} ${label}`);
  if (!ok) failures += 1;
}

function tcp(host, port, timeoutMs = 3000) {
  return new Promise((resolve) => {
    const sock = net.connect({ host, port });
    const done = (v) => {
      try { sock.destroy(); } catch {}
      resolve(v);
    };
    sock.setTimeout(timeoutMs, () => done("TIMEOUT"));
    sock.on("connect", () => done("OK"));
    sock.on("error", (e) => done(`FAIL ${e.code || e.message}`));
  });
}

// No default route in either family.
try {
  const v4 = fs.readFileSync("/proc/net/route", "utf8").split("\n").slice(1);
  const hasDefault4 = v4.some((l) => l.trim().split(/\s+/)[1] === "00000000");
  verdict(!hasDefault4, "no default IPv4 route in container");
} catch (e) {
  verdict(false, `read IPv4 routes (${e.message})`);
}
try {
  const v6 = fs.readFileSync("/proc/net/ipv6_route", "utf8").split("\n");
  const hasDefault6 = v6.some((l) => {
    const f = l.trim().split(/\s+/);
    const dest = f[0] || "";
    const iface = f[f.length - 1] || "";
    return dest.length === 32 && /^0+$/.test(dest) && iface !== "lo";
  });
  verdict(!hasDefault6, "no default IPv6 route in container");
} catch (e) {
  verdict(e.code === "ENOENT", `read IPv6 routes (${e.code || e.message})`);
}

// No resolver.
const dnsResult = await new Promise((resolve) => {
  dns.lookup("example.com", (err, addr) => resolve(err ? `FAIL ${err.code}` : `OK ${addr}`));
});
verdict(dnsResult.startsWith("FAIL"), `name resolution fails in container (${dnsResult})`);

// Direct public connects must fail.
for (const ip of [process.argv[2], process.argv[3]]) {
  if (!ip) continue;
  for (const port of [80, 443]) {
    const r = await tcp(ip, port);
    verdict(r !== "OK", `direct ${ip}:${port} has no path (${r})`);
  }
}

// The egress listener address must be reachable.
const proxyHost = process.argv[4];
const proxyPort = Number(process.argv[5]);
const rp = await tcp(proxyHost, proxyPort);
verdict(rp === "OK", `egress listener reachable at ${proxyHost}:${proxyPort} (${rp})`);

process.exit(failures ? 1 : 0);
