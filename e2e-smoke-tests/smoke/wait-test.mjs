// Poll the smoke test server from inside the container until it
// answers, up to about 30 s.
for (let attempt = 0; attempt < 60; attempt += 1) {
  try {
    const res = await fetch('http://127.0.0.1:8099/test.html');
    if (res.ok) {
      console.log('PASS smoke server answering');
      process.exit(0);
    }
  } catch {
    // not up yet
  }
  await new Promise((r) => setTimeout(r, 500));
}
console.error('FAIL smoke server did not answer');
process.exit(1);
