# How to build a rotation

The steps that follow from the [laws](rotation-theory.md). The program `construct` does them all; `solve` starts from rounds built the same way and then improves them
([../search/solve.md](../search/solve.md)). In practice run `solve`; the steps help to understand its result or to write a rotation by hand.

You need the effects of the squad, cooldowns, energy and frames.

1. **What is available.** Which effects the squad can turn on, and what each needs.
2. **The carry.** The one with the greatest damage per second of the field under all contributions. It is easier to build a rotation for each and compare.
3. **The casts.** For each character those that add more than the price of their time (law 1). Take a rough λ first, then the one from the result.
4. **The period and energy recharge** (law 2). From below, the slowest resource among the casts. Compare a short period with a long one, each with its own energy recharge. If one cast lengthens the period, compare: with it, without
   it, and "if ready".
5. **The order and the number of turns, together.** Supports first, the carry last. Try all orders of supports, and choose the turns anew for each: with the turns fixed first, Varka got stuck on a wrong order and lost
   3 %. Try a second turn for a support whose contribution is shorter than the round (law 7).
6. **The rest of the field** goes to the carry.
7. **Refine.** Repeat from step 3 with the new λ while the casts change, then `polish`, then artifacts.

**What to expect.** On three squads the steps alone gave 94–97 % of the best rotation known then, and with a search after them 97–99 %. The loss is mostly in what the carry does on the field.

## By program

```sh
target/release/construct crates/ananke/tests/fight/varka.txt -o out -one -all -carry varka -orders
```

Without `-carry` every character is tried as the carry. `-exits 1` forbids second turns. `construct` can make different rounds; `solve build.txt -from found.txt` makes them equal.
