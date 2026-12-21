# Privacy

## What stays on the device

RYVEXEL is designed for local processing. Scan results, settings, quarantine metadata, and history are stored in a local SQLite database under the application data directory resolved by Tauri.

## What is not collected by this build

This repository does not ship telemetry, analytics SDKs, advertising identifiers, or donation payment endpoints. Store advertising stays hidden until a shop URL and text are provided by the owner.

## Network

The application may use the network only when a future owner-approved update or indicator-import feature is configured. Until such a feature is documented and enabled, treat network use as out of scope for product claims. You can keep the host offline; local scan and quarantine features that already exist do not require a server.

## Quarantine and cleanup

Quarantine and cleanup operate on paths you select. Files are not uploaded by those features in this build.
