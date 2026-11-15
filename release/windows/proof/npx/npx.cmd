@echo npx %*>>"%PROOF_LOG%\npx_calls.txt"
@powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\stand_in_proof_acp.ps1"
