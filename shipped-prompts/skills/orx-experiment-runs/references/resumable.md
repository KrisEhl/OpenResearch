# Runs that can be restarted

A run on `--backend local` or `ssh` can lose its machine: it goes to sleep, is
switched off, or the user takes it offline. orx never restarts a run by itself.
The user can restart it, on the same machine or another one, and then a run
that saved its progress continues instead of starting over.

Every such run gets:

- `ORX_CHECKPOINT_DIR`: a folder that is the same for every attempt of this
  run. It is not set inside a container.
- `ORX_ATTEMPT`: 1 for the first start, 2 after the first restart.

Launch with `orx exp run <exp> --resumable` only when the code does all of this:

1. At start, look in `ORX_CHECKPOINT_DIR` for the newest checkpoint and continue
   from it. With none, start from zero.
2. Save at a fixed cadence, such as every 10 minutes or every N steps. Write
   to a temporary file in the same folder, then rename it.
3. Keep the last two or three checkpoints and delete older ones. orx copies
   the folder to the user's computer every 10 minutes and stops copying past
   4 GB.
4. On a stop signal, exit quickly. Do not write a checkpoint in the handler.
5. Report where the run is after a restart: `progress(total=5000, start=3000)`.

```python
import os, glob, torch
ckpt_dir = os.environ.get("ORX_CHECKPOINT_DIR")
saved = sorted(glob.glob(f"{ckpt_dir}/step-*.pt")) if ckpt_dir else []
step = 0
if saved:
    state = torch.load(saved[-1]); model.load_state_dict(state["model"]); step = state["step"]

def save(step):
    tmp = f"{ckpt_dir}/.tmp-{step}"
    torch.save({"model": model.state_dict(), "step": step}, tmp)
    os.replace(tmp, f"{ckpt_dir}/step-{step:09d}.pt")
    for old in sorted(glob.glob(f"{ckpt_dir}/step-*.pt"))[:-3]:
        os.remove(old)
```

Results the user must not lose with the machine, such as a final table, also
belong in `ORX_CHECKPOINT_DIR`.

When a run's machine stops answering, orx tells you. You cannot restart it:
tell the user, who has "Restart" next to the run in the chat's runs list.
`orx queue` lists such runs and whether their checkpoints reached the user's
computer.
