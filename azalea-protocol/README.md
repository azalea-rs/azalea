# `azalea-protocol`

A complete and (usually) up-to-date library for sending and receiving Minecraft packets.

Since this is a low-level crate, it'll be up to you to use packets in the
correct manner. This also means that things such as the handshake sequence will
not be performed for you. This is desireable if you're building something like a
client or server library from scratch.

If you want a batteries-included framework that reimplements the entire
Minecraft client (sans rendering), please see [`azalea`](https://azalea.rs/azalea/)!

See [`crate::connect::Connection`] for usage.
