# Searchers

Listen for transactions over a WebSocket, then bid by sending a backrun. The interface follows the one other Ethereum order flow auctions use, so an existing client should need few changes.

## Getting a key

We approve searchers by hand. [Contact us](README.md#questions) to get started. Rate limits are set per key. The default is 50 bids per second.

## Listen for transactions

Connect to `wss://ofa-rpc.ultrasound.money/?api_key=<key>` and subscribe:

```jsonc
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "eth_subscribe",
  "params": ["ofa_partialPendingTransactions"]
}
```

The response carries the subscription id:

```jsonc
{ "jsonrpc": "2.0", "id": 1, "result": "0x1" }
```

You then get every transaction that is open at that moment, followed by each new one as it arrives. If you reconnect, you don't miss anything you can still bid on.

Each transaction is an event:

```jsonc
{
  "jsonrpc": "2.0",
  "method": "eth_subscription",
  "params": {
    "subscription": "0x1",
    "result": {
      "hash": "0x…",       // use this to target the transaction in a bid
      "chainId": "0x1",
      "type": "0x2",
      "from": "0x…",
      "to": "0x…",
      "nonce": "0x2a",
      "value": "0x0",
      "data": "0x…",
      "accessList": [],
      "gas": "0x7a120",
      "maxFeePerGas": "0x…",
      "maxPriorityFeePerGas": "0x…"
    }
  }
}
```

The signature (`v`, `r`, `s`) is left out. The other fields depend on the transaction's `type`:

| Type                            | Difference from the example                                                                        |
| ------------------------------- | -------------------------------------------------------------------------------------------------- |
| `0x0` legacy, `0x1` access list | `gasPrice` instead of `maxFeePerGas` and `maxPriorityFeePerGas`                                    |
| `0x4` EIP-7702                  | Adds `authorizationList`, with the signature removed from each authorization                       |

## Bid with eth_sendBundle

Send bids as an HTTP POST to `https://ofa-rpc.ultrasound.money/?api_key=<key>`. The WebSocket only accepts `eth_subscribe`.

```jsonc
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "eth_sendBundle",
  "params": [
    {
      "txs": [
        "0x…",  // String, hash of the transaction you are backrunning
        "0x…"   // String, your signed raw backrun transaction (hex)
      ],
      "blockNumber": "0x194ca7b"  // (Optional) String, hex-encoded target block number; defaults to the next block
    }
  ]
}
```

Response:

```jsonc
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "bundleHash": "0x…",
    "simulation": {
      "success": true,
      "payment": "0x4a9b6384488000"  // what the backrun pays the builder, in wei (hex)
    }
  }
}
```

A response with a `bundleHash` means we accepted the bid, not that it won.

### Simulation

We simulate each bid on the latest block and return the result. A bid that fails looks like this:

```jsonc
"simulation": { "success": false, "error": "intrinsic gas too low" }
```

Treat it as a hint. We send a failing bid to builders anyway, and a successful one can still fail to land.

The response can take up to 1 second. Builders get your bundle before we wait for the simulation, so this does not delay your bid. If our node has no answer within that second, `simulation` is `null`.

### Paying your bid

Pay the builder from inside your backrun by sending ETH to `block.coinbase`. That payment is your bid. If your bundle does not land, you pay nothing.

We set the refund fields for the builder, based on the flow provider's settings. The refund comes out of what you pay the builder, so you don't pay it separately.

### Rules

We reject a bundle when:

- The target hash is unknown to us, or its auction has closed.
- The target is not the first entry in `txs`.
- There is not exactly one backrun after it.
- The backrun is a blob transaction.
- The backrun is not signed for chain ID 1 (560048 on Hoodi).
- `blockNumber` has already passed, or is later than the auction's last block.
- The bundle has any field other than `txs` and `blockNumber`. The error names the field. We don't ignore fields such as `revertingTxHashes`, because that would change what your bid means.

If our node has not seen a new block for 60 seconds, we answer bids with a "temporarily unavailable" error.

### How long a bid lasts

A bid is valid for one block: the one in `blockNumber`, or the next block if you leave it out. To stay in the auction, bid again on each new block until it closes.

An auction closes when the transaction's nonce is used on chain, or after 25 blocks. If the flow provider replaces a transaction, the new one arrives on the stream with its own hash. Bid on that one instead.

Bids cannot be replaced or cancelled in the first version.

## Who wins

We send every valid bid to block builders, and each builder includes the bundle that pays it most. We do not rank or filter bids by their simulation result.
