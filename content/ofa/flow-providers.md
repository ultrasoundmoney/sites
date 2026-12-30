# Flow providers

Send us signed transactions the way you would send them to any Ethereum RPC. Wallets and apps can use the same call.

## Getting a key

We issue keys by hand. [Contact us](README.md#questions) with the kind of flow you have and the settings you want:

| Setting               | Default                | What it does                                                                    |
| --------------------- | ---------------------- | ------------------------------------------------------------------------------- |
| Refund address        | The transaction sender | Where builders pay the refund                                                   |
| Refund percentage     | 95%, or 90% if you also send to other auctions | Share of the backrun's payment to the builder that is refunded |
| Send without a bid    | On                     | Whether we also send the transaction to builders on its own, without a backrun  |

Settings apply to every transaction sent with the key. If the sender should not receive the refund, for example because it is an operator's wallet, set a refund address.

If another flow provider already sent us the same transaction and it is still open, the first provider's settings apply.

With "send without a bid" off, a transaction only reaches builders as part of a searcher's bundle. If nobody bids, it does not land through us.

## eth_sendRawTransaction

```jsonc
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "eth_sendRawTransaction",
  "params": [
    "0x…"  // String, signed raw transaction (hex)
  ]
}
```

Response, with the transaction hash:

```jsonc
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": "0x…"
}
```

With curl:

```sh
curl "https://ofa-rpc.ultrasound.money/?api_key=$API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"eth_sendRawTransaction","params":["0x…"]}'
```

A successful response means we accepted the transaction, not that it has landed. Check inclusion on chain, as you would with any other RPC.

We reject:

- Blob transactions (type 3).
- Transactions that are not signed for chain ID 1 (560048 on Hoodi), including old-style transactions without a chain ID.
- New transactions while your key is at its limit of open transactions, with error code `-32005`. The default limit is 1,000, and replaced versions count until they close.

## How long we try

We keep offering a transaction to searchers and builders until one of these happens:

- Its nonce is used on chain, by this transaction or another one.
- 25 blocks have passed.

## Replacing a transaction

Send a new transaction with the same sender and nonce. It replaces the earlier one in our auction, and new bids must target the new hash.

A builder may already hold the earlier transaction, so it can still land. Only one of the two can, because they share a nonce.

## Refund details

- The refund is a percentage of what the backrun pays the builder. Our own builder [subtracts the gas](README.md#refunds) for paying it.
- A transaction that nobody backruns earns no refund.
- The builder pays the refund in the same block, to your refund address.
- A builder can discard a bundle whose refund is too small to cover the gas for paying it. The transaction can still land on its own if "send without a bid" is on.

## What we don't do

The first version does not offer:

- **Revert protection.** A transaction that reverts can still land and cost gas.
- **Bundles from flow providers.** Send single transactions.
- **Read calls.** Use your usual RPC for calls such as `eth_call` and `eth_getTransactionReceipt`.

If you need one of these, [let us know](README.md#questions).
