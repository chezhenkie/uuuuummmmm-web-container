# Docker disk bloat plan

Status: paused after the 2026-12-20 architecture failure verdict. The Firecrawl-centred rebuild in `docs/specsheet/` and `ARCHITECTURE-FAILURE-REPORT.md` takes priority. Do not resume this plan, send researchers, or change Docker Desktop settings until the owner directs it. The leads below stay unverified.

## Goal
Tackle Docker Desktop VM disk bloat now. Running the stack or container on first use must not restart the bloat, and the VM disk stays under 6 GiB without a manual rescue every time. Remember the start: after cleanup the vhdx sits at 3.21 GB and the owner reports bloat starts again on first use.

## Leads and evidence so far
Sourced findings and one host measurement only. Treat everything below as leads to verify, not settled truth; the researcher checks them before any setting changes.
- Docker Desktop runs on the Hyper-V backend; all engine data lives in one dynamic VM disk, default `%ProgramData%\DockerDesktop\vm-data\DockerDesktop.vhdx`.
- Dynamic VHDX files grow with guest writes and do not shrink when files are deleted inside Docker. Deleting images, build cache or containers frees guest space; the host file shrinks only on Docker Desktop stop/start compaction.
- 2026-12-19 cleanup: 11.33 GB vhdx -> 3.214 GB after stop/start, 1 pinned image `webmoat-container:0.1.0` (2.253 GB), 0 containers, 0 volumes, 0 build cache. The 11.33 GB came from a 7.182 GB build cache and stale images, since removed.
- Inside the VM the 3.2 GB baseline is: containerd image store 2.26 GB (1.60 GiB unpacked snapshots plus 542 MB compressed content blobs), preallocated 1 GiB swap file, about 4 MB other Docker state.
- Web search leads: dynamic VHDX does not auto-shrink; prune then trim, then Docker Desktop stop/start or Optimize-VHD/diskpart compaction; sparse WSL/disk options are reported unreliable. Docker Desktop settings list `diskSizeMiB` (disk usage limit) and `swapMiB` (0-4096, default 1024) in `settings-store.json`.
- Observed in this session: a full container smoke run (both browsers, real scrapes, about 1.1 GiB memory) left the vhdx unchanged at 3.245 GiB and guest usage unchanged at 3,337,367,552 bytes. So normal container use did not regrow the disk in that run; local builds, pulls, loads and cache are the suspected drivers.
- Open issue: two tiny probe containers allocated one extra 32 MiB VHDX block (3.214 -> 3.245 GiB), not reclaimed without compaction. The owner reports bloat returns on first use, so the fix must bound growth and prove use leaves it flat.
- Unverified leads that must not be assumed: whether lowering `DiskSizeMiB` resizes in place, requires a VM disk reset, or loses the image and `webmoat-net`; whether changing `SwapMiB` triggers a reset; the minimum supported `DiskSizeMiB`; whether Docker Desktop has an official disk limit/cleanup/auto-compact flow and exact keys/CLI; whether the proof-live ask path (not only the smoking container) leaves the disk flat; whether the compressed blob copy can be reclaimed safely.

## Steps
0. Send out researcher(s) first (subagent) and wait for their report before changing Docker Desktop or its settings. Questions: verify the leads above against official Docker Desktop docs, Microsoft Hyper-V/VHDX docs, and upstream issue reports with links; confirm how the disk usage limit (`DiskSizeMiB`) and `SwapMiB` are officially set on Windows Hyper-V in Docker Desktop 4.102, allowed ranges, and whether lowering them resizes in place or resets the VM disk and loses images/network/volumes; confirm what Docker Desktop does on stop/start (compaction) and whether any official automatic reclaim exists; confirm what normal first use writes (container run, `docker load`, build cache,
containerd snapshotter blobs, swap) and safe ways to keep it flat; report exact file paths/keys, risks, recovery steps, and source links. No edits outside the workspace from the researcher.
1. Record the starting state with `docker system df -v`, container list and vhdx size before any Docker work. Review the researcher report with the owner; drop or rewrite any lead it does not support.
2. Apply the Docker Desktop built-in limits: stop Docker Desktop, set `DiskSizeMiB` to 5120 (5 GiB cap, under the 6 GiB rule) and `SwapMiB` to 512 in the Docker Desktop settings file, start Docker Desktop. Confirm the create request carries `diskSizeMiB` 5120.
3. If the engine recreates the VM disk on the smaller limit, reload the pinned image from the release tar in `releases/`, verify the image ID equals the pinned digest, and restore `webmoat-net`.
4. Prove first use: run the container smoke (both engines) and the proof-live ask path; record vhdx size and `docker system df -v` before and after; confirm vhdx stays under 6 GiB and does not grow after use beyond a stable high-water mark.
5. Keep the steady-state rule: no local Docker builds, pulls, loads or extra images; GHA only for container builds; prune only containers, dangling images and build cache (never volumes or `webmoat-net`); use Docker Desktop stop/start to compact when the high-water mark rises.
6. Record results in the handoff, finish kanban task #83, keep scratch empty.

## Success criteria
- vhdx under 6 GiB after limits are applied and after first use.
- A real container smoke run leaves vhdx and guest usage flat.
- Only the pinned `webmoat-container` image remains; 0 containers, 0 volumes, 0 build cache.
- The handoff states the durable limit and procedure, not only a cleaned snapshot.
