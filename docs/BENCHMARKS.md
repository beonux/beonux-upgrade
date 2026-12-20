# beonux-upgrade · verification notes

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| Failed boot to fallback | No verified recovery time | An isolated VM with two bootable entries |

Record the image hashes, entry names and boot counters before and after every trial. Keep the VM console log. Repeat with an unavailable greeter and a failed service. Verify a successful fallback and an unchanged test file before reporting a recovery time.

Record the commit with `git rev-parse HEAD`, the environment and the complete output. A successful source check cannot establish desktop speed, hardware compatibility or recovery after a power loss.
