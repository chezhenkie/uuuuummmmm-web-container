#!/usr/bin/env bash
# Fake container runtime for spool-roundtrip rejection checks. The
# definition points start, probe and state here instead of a runtime:
# start writes one malformed or oversize result file by .part rename
# exactly as the entrypoint would, state follows the end marker, and
# probe is /bin/echo healthy in the generated definition. Extra
# definition argv (advertise, memory) is ignored beyond position 3.
mode=${1:?mode required}
in_dir=${2:?in dir required}
out_dir=${3:?out dir required}

case "$mode" in
  state)
    if [ -f "$in_dir/end" ]; then
      echo "exited 0"
    else
      echo "running 0"
    fi
    ;;
  malformed|oversize)
    task_id=""
    for f in "$in_dir"/*.json; do
      [ -e "$f" ] || continue
      case "$(basename "$f")" in
        batch.json) continue ;;
      esac
      task_id=$(basename "$f" .json)
      break
    done
    if [ -z "$task_id" ]; then
      echo "fake-container: no task file in $in_dir" >&2
      exit 1
    fi
    part="$out_dir/$task_id.json.part"
    final="$out_dir/$task_id.json"
    if [ "$mode" = malformed ]; then
      printf '{broken result\n' > "$part"
    else
      truncate -s 18000000 "$part"
    fi
    mv "$part" "$final"
    ;;
  *)
    echo "fake-container: unknown mode $mode" >&2
    exit 1
    ;;
esac
