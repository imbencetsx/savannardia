# savannardia

A personal fork of Ardia for macOS, [Linux](linux/README.md) and [experimental Windows](release/README.md). This folder holds the plugin, native views
and small patches that connect them to Ardia at build time.

From the repository root, with your changes committed, run

```sh
./savannah.sh update
```

This merges the latest stable Ardia release and installs the updated app.
To use the Windows or Linux build from the Mac: `./savannah.sh try windows` or `try linux` ([how it works](release/README.md#use-it-from-your-mac)).
Open the [owner’s guide](guide.html) locally for setup, recovery and examples.
