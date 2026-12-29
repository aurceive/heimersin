# Laws of rotations

How a good rotation follows from the properties of the squad. Every law can be refuted; beside it is how well it was checked. How to build a rotation
with them: [build-rotation.md](build-rotation.md). All tables: [theory-tests.md](theory-tests.md). The words "round", "turn" and "cast" are defined in [rotation.md](rotation.md).

**What the checks are worth.** They were made on 2026-12-22 to 2026-12-24 on three squads (user, Varka, Flins), before the random delay and before equal rounds. Laws 1, 4 and 5 were measured on
user without chance, on an incomplete set of pieces. The KQM database shows what people do, not that it is best.

## The model

The field is a single machine: one character at a time. A turn takes the field, spends resources (cooldown, energy) and gives two kinds of use:

- **damage** now and from off the field;
- **a contribution:** an effect that strengthens the hits of others until it ends.

**The carry** is the character who gains most from the free field. Rounds repeat with a **period** T. The damage is almost a sum of the contributions of pieces, if the two previous
ones are remembered (R² 0.97), so turns can be judged separately.

## 1. The price of time

The goal is a ratio: all damage over all time. Let λ be the best DPS that can be reached. The best rotation has the greatest **damage − λ · time**.

So **an action is worth it if it adds more damage than λ × how much it lengthens the round,** counting how it strengthens others. This is mathematics, not a hypothesis. For user short turns of supports paid back
2–6 times, and Odette's burst, which lengthens the round by 6 s, did not.

## 2. The period and energy recharge are chosen together

T is not less than the slowest cooldown that is used every round, nor than the time to collect energy for it. There is no hard limit from above.

- **There may be more than one good period,** and energy recharge decides which is better: for user about 20.5 s and 24 s, almost equal between them.
- **Beyond the edges DPS falls quickly:** for user by 13–17 % under 20 s; Varka and Flins have one narrow peak.
- **People do the same:** the period is 1.10 of the longest burst cooldown (median of the database).

## 3. Every cast has its own rhythm

The number of casts per round comes from their own cooldown and energy. Usually it is one burst per round, but a short cooldown gives several (Flins, two), and a lack of
energy gives one in two rounds (Ineffa, Columbina, Sucrose).

*The first wording, "one burst per round", was refuted by Flins.*

## 4. Investments first, then the return

A contribution works until it ends, so supports go before whom they strengthen, and **the carry is last**. Third instead of last cost 4–8 %, first 12–16 %, on all three squads. The loss is at the edges of the fight.

## 5. The order of supports matters when somebody's time is short

Two supports can change places if both contributions live to the end of what they strengthen. The order matters when one is shorter than needed (it goes closer to the carry), strengthens or
charges another, or makes another available (both go earlier). For user the order changed 1.9 %, for Flins 14 %, for Varka 25 %. **Until the times are counted, try all orders.**

## 6. The field of the carry is the rest

Supports take the field for as long as it pays by law 1, the carry gets T minus their turns. So the length of the carry's piece follows from the period and is not a free choice. The carry has 0.60 of
the field in the database, 0.57–0.67 in the three squads.

## 7. A contribution should cover all the damage of the round

A short contribution right before the carry covers only the carry's time. A second turn of the support pays when all three are true:

- **the contribution is shorter than the round;**
- **those whom it strengthens deal much damage off the carry's field;**
- it adds more than the price of the extra turn (law 1).

For Flins, joining two turns of Sucrose into one cost 3.8 %: the damage of Ineffa and Columbina lost its resistance shred. Varka and user do not need it: little damage off the field, or long contributions. *The rule was
derived from the same three squads; no prediction for a new squad has been checked.*

## When there is no energy from enemies

**Rounds are tied by energy:** a burst in one round takes it from the next. So the plan of bursts for the whole fight comes before the contents of rounds. A burst that lacks energy is better every
second round than paid for with energy recharge (Nicole), and the round becomes longer ([no-energy.md](../search/no-energy.md)).

## What the theory does not say

- **What the carry does on the field.** Among pieces of the same length the spread is tens of percent; the fight decides.
- **What pair of buffs to look for.** One buff gives up to 20 % of the damage, an overlap of any two no more than 2 % ([lines.md](lines.md)). Covering the damage matters more.
- **Chance.** A late particle shifts the period.
- **Squads without a single carry.** Laws 4 and 6 would have to be written again.

## What to check next

| Statement | How to refute it |
| --- | --- |
| Law 7 says in advance who needs a second turn | a new squad: predict by the times of contributions and the damage off the field, then build |
| The times of contributions predict the order of supports | predict the order for a squad before the fight |
| The loss at the start is only the edge of the fight | the same orders on 12 rounds |
