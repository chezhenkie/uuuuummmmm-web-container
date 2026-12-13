// In-container probe for egress-only.sh. Runs inside the webmoat
// container while a batch is live. Expects: DNS resolution fails
// (the container has no usable nameserver) and a TCP connect to the
// egress listener address succeeds.
// Usage: node egress-probe.mjs <unused> <unused> <proxy-host> <proxy-port>
import net from "node:net";
import dns from "node:dns";

let failures = 0;
function verdict(ok, label) {
  console.log(`${ok ? "PASS" : "FAIL"} ${label}`);
  if (!ok) failures += 1;
}

const dnsResult = await new Promise((resolve) => {
  dns.lookup("example.com", (err, addr) => resolve(err ? `FAIL ${err.code}` : `OK ${addr}`));
});
verdict(dnsResult.startsWith("FAIL"), `name resolution fails in container (${dnsResult})`);

const proxyHost = process.argv[4];
const proxyPort = Number(process.argv[5]);
const rp = await new Promise((resolve) => {
  const sock = net.connect({ host: proxyHost, port: proxyPort });
  const done = (v) => { try { sock.destroy(); } catch {} resolve(v); };
  sock.setTimeout(3000, () => done("TIMEOUT"));
  sock.on("connect", () => done("OK"));
  sock.on("error", (e) => done(`FAIL ${e.code || e.message}`));
});
verdict(rp === "OK", `egress listener reachable at ${proxyHost}:${proxyPort} (${rp})`);

process.exit(failures ? 1 : 0);
