# Ultra Sound OFA

An order flow auction for Ethereum mainnet. You send us transactions, searchers compete to backrun them, and most of what they bid is refunded to you.

- **[Flow providers](flow-providers.md)**: send transactions and receive refunds.
- **[Searchers](searchers.md)**: listen for transactions and bid to backrun them.

## How it works

1. A flow provider sends us a signed transaction with `eth_sendRawTransaction`.
2. We stream it to connected searchers, without its signature.
3. We also send the transaction on its own to block builders, so inclusion does not wait for a bid.
4. A searcher who finds an opportunity sends us a bundle: the transaction's hash, followed by one signed backrun. The backrun pays the searcher's bid to the builder.
5. We put the original transaction in front of the backrun, add the refund instruction and send the bundle to block builders.
6. A builder that includes the bundle pays the refund in the same block.

A backrun can only come after the transaction it targets. We reject bundles that put anything in front of it.

## Who picks the winner

The builders do. We pass on every valid bid, and each builder includes the bundle that pays it most. The refund percentage is the same for every bid on a transaction, so the bid that pays the builder most also refunds the most.

Bundles go to the major Ethereum block builders, including [our own](https://builder-docs.ultrasound.money/). Any of them can win the block, so reaching several gives a transaction a better chance of landing quickly.

## Refunds

The default refund is 95% of what the backrun pays the builder, for transactions you send only to us. The rest stays with the builder and the proposer. The OFA takes no part of a bid.

If you send the same transaction to other auctions too, we start at 90%. Only one version can land, and builders favor the one that leaves them more, so a slightly lower refund gives ours a better chance.

These are starting values. We expect to adjust the defaults as we learn what lands.

[Our own builder](https://builder-docs.ultrasound.money/) subtracts the gas for the refund payment, about 29,000 gas at the block's base fee. You therefore receive slightly less than the set percentage, and the difference matters most on small bids. If the refund does not cover that gas, our builder leaves the bundle out. Other builders may handle this differently.

Builders pay backrun refunds directly to your refund address on chain, so that money never passes through us.

BuilderNet also runs its own refund program. When a transaction lands there without a backrun, any refund from that program goes to us. We intend to refund this value too, but don't pass it on automatically yet. It does not reduce your refund from a backrun.

If you spot value from your exclusive flow that reached us and was not refunded to you, [tell us](#questions) and we'll happily refund it.

## Who sees a transaction

| Who                | What they see                          | When                           |
| ------------------ | -------------------------------------- | ------------------------------ |
| Approved searchers | Every field except the signature       | As soon as we receive it       |
| Block builders     | The full signed transaction            | As soon as we send it to them  |
| Public mempool     | Nothing from us                        | Never                          |

We approve each searcher individually and can revoke a key. A searcher cannot submit your transaction elsewhere, because they never receive its signature. They do learn what it is about to do before it lands.

## Endpoints

| Use                                 | URL                                                 |
| ----------------------------------- | --------------------------------------------------- |
| Send transactions, send bundles     | `https://ofa-rpc.ultrasound.money/?api_key=<key>`   |
| Listen for transactions             | `wss://ofa-rpc.ultrasound.money/?api_key=<key>`     |

To test on Hoodi, use the same paths on `ofa-rpc-hoodi.ultrasound.money`. Hoodi needs its own key, so [ask us](#questions) for one.

All calls are JSON-RPC 2.0. Every call needs an API key in the `api_key` query parameter. A key belongs to either a flow provider or a searcher. Treat the full URL as a secret, because it contains the key.

### Errors

- A missing or unknown API key returns HTTP 401.
- Every other rejection returns HTTP 200 with a JSON-RPC `error`, whose message says why.
- Going over a limit returns error code `-32005`. This covers a searcher's [rate limit](searchers.md#getting-a-key) and a flow provider's [limit on open transactions](flow-providers.md#eth_sendrawtransaction).

## Questions?

Telegram: [@smilingalex](https://t.me/smilingalex).

Email: [contact@ultrasound.money](mailto:contact@ultrasound.money).
