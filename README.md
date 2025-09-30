# Celestia Local Devnet Testing

This repo contains:

- a [Docker Compose file](./docker-compose.yml) that setsup a single-node `celestia-appd` instance with a prefunded account setup
- a [Rust program](./src/main.rs) that starts the single-node, fires test transaction(s), and stops the node.

## Running Tests

The full e2e test is the `main` program:

```sh
cargo r
```

## Dev account

Used with compose and [dev.env](./dev.env) file, there is a _**DEVELOPMENT ONLY**_ key:

> Dev mnemonic for use with `cel-key`:
> unique jaguar empower frozen task napkin brisk web popular forest plastic repeat buffalo tape iron reject flat aim laundry latin tattoo input camera above
>
> private key:
> 0x86877e42c2d145b694e12e1f1bea7c837113737a4dd52e0ea7e900251d51bfe9
>
> address:
> celestia1hkrz4dw26z69kmrfzjy0r0kjnkh5jkle3376nl
