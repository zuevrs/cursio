- **A Python plugin**: it is `python3 -B src/main.py` in the plugin's folder, with the scrubbed environment above (so no `PYTHONPATH`, no virtual environment unless `run` names its `python`), and it
  has the standard library only. It is stopped when its memory goes over the cap. What the approval pins is every `.py` file of `src/` and the folders below it, so the SDK's copy is part of
  what the person approved (a module that it loads from elsewhere is not).
