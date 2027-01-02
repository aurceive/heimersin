# The HP of an enemy that never dies

**A record of measurements,** 2027-01-02, engine version 9. The condition: [v1.md](../v1.md#the-hp-of-the-enemy). The code: `crates/pronoia/src/search/hp.rs`.

## What depends on it

The texts of all 140 characters, 282 weapons and 65 sets on gi.yatta.moe were searched for the HP of an opponent.

| Effect | Works |
| --- | --- |
| Wolf's Gravestone: ATK of the team, 12 s, once in 30 s | below 30 % |
| Razor C2 | below 30 % |
| Albedo A1, Yanfei C2, Eula C4, Ayato C1 | below 50 % (Ayato: 50 % or less) |
| Diluc C1 | above 50 % |
| Chongyun C6 | when the enemy has a smaller share of HP than he; in the standard conditions after the first hit |
| Brave Heart, four pieces. **ananke does not know this set** | above 50 % |

They change damage and CRIT Rate. None gives energy or changes a cooldown directly.

## Which HP

Compared with the HP that equals the damage of the same fight, 100 fights, six rounds. The best rotations of the Base with Wolf's Gravestone R1, stats not
chosen again:

| DPS, % | Always full | 1 % a second | A first fight without the effect gives the HP |
| --- | ---: | ---: | ---: |
| Varka | −1.04 | +1.24 | +0.04 |
| Mavuika | −0.93 | +0.84 | +0.09 |
| Varesa, Mavuika's weapon | −1.07 | +0.34 | +0.02 |
| Diluc C0 | −0.91 | +0.30 | +0.05 |

- **1 % a second reaches 30 % at 70 s.** By damage it happens at 74–116 s in our 30 rotations, after 70–76 % of the fight, so here it counts too much. In
  a fight of four rounds (70 s, Varesa) the effect never came, −1.16 %.
- **In the standard conditions** the Diluc C2 team of the Base is 1.4 % too low and the team with Albedo 0.75 %.

## One HP for all fights

The HP is the mean damage of 300 fights, not the damage of each. The DPS differs by 0.03 % at most, less than its random error. An enemy has the same HP in every fight, and there is
one equation instead of 300.

| Way | Frames played, a plain count is 1 |
| --- | ---: |
| An own HP for every fight, the first guess from a fight without the effects | 1.35–1.72 |
| The same, a better first guess | 1.08–1.38 |
| **One HP for all fights** | **1.07–1.18** |
| The HP is known | 1.00 |

The time of the finished code is about 1.2 of a plain count (five teams, one thread).

- **A wrong HP matters little:** 1 % off moves the DPS by 0.12 % at most, 3 % by 0.32 %.
- **The answer is almost always the only one.** With an own HP for every fight 3 fights of 2,100 had two, up to 0.04 % apart. From a guess 3 % too high the code comes to the same
  DPS within 0.1 % (`tests/hp.rs`).

## In the search and the ranking

`ranking`, `suit` and `artsearch` take `-hp`. Every build or rotation is judged with its own HP; stats are chosen with the HP of the build before that.

- **The ranking takes the same time:** three weapons of Diluc C2, 66 s with the HP and 74 s without (one run each). Their distances to the best moved by about 0.1 %.
- **The search for a rotation does not need the HP.** A search was tried where all rotations meet the same enemy, with the HP of a known rotation or of what 80 % of the time
  found in the standard conditions. Varka with Wolf's Gravestone, 4 threads, all judged with their own HP:

  | Search | Usual | With the HP |
  | --- | --- | --- |
  | From nothing, 50 s, three seeds | 123,311; 122,666; 123,348 | 121,588; 123,422; 122,257 |
  | From the rotation of the Base (122,325), 15 s, three seeds | 122,328; 122,328; 122,325 | 122,421; 122,325; 122,328 |

  It is not better, so it was removed. Find the rotation with `solve`, then count it with `score -hp`.

## On the site

"Enemy HP" on the Rotation tab of an own team, off by default. The HP is found again for every number (`conditions` in `crates/app/src/eval.rs`), and the page shows it beside the switch. If nothing in the
team looks at the HP, the fight is the usual one and the page says so. Artifacts are picked and stats fitted with the HP of the build at hand, then every result is counted with its own. The search for a
rotation plays against full HP, for the reason above, and what it finds is counted with the HP. Exported configs do not hold the choice; links and files of teams do.

## Not done

- The Base does not know the condition.
- **The marks of [`steady`](../journal.md#another-rotation-after-a-swap-suit)** are for the standard conditions. With `suit -hp` no swap is steady while something in the team looks
  at the HP of the enemy. The Blackcliff weapons keep the mark otherwise: the enemy still never dies.
