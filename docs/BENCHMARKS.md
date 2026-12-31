# Measurements

`make bench` fails when a step takes far longer than it did: each limit is about ten times what a laptop of 2020 needs.

| What | Time | Environment |
| :--- | ---: | :--- |
| Read a list of four files | 0.8 µs | Ryzen AI 9 HX 370, 31 December 2026 |
| Choose the way back | 0.2 µs | The same |
| The checksum of 4 KiB | 17 µs | The same |

Each number is the fastest of five rounds. An update itself takes as long as the network and the disk do; these steps are not what a person waits for.

Not measured yet: how long a computer needs from a failed start back to the version before. To measure it, use a virtual computer with two versions, make the login screen of the new one fail, and take the time from the start to the login screen of the old one. Keep the log of the console, and look at the commit with `git rev-parse HEAD`.
