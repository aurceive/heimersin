# The strongest team out of the characters one owns

Date: 2026-12-30. The question: one to three characters are chosen, everyone else is free, everybody wears what they wear. Which team of
four deals the most damage? With about 70 characters there are some 50,000 teams around one chosen character, and a search for a rotation
takes about a minute of a whole computer ([solve.md](solve.md)), so most teams have to be left out by something cheaper.

The code: `scout` in `crates/pronoia/src/search`, the question `scout` of `crates/web`, the page `crates/app/ui/strongest.js`.

## The steps

| Step | Teams | What happens to each | Time of one thread per team |
| --- | --- | --- | --- |
| Going over | all | every order of the supports around the character on the field, one simple round, no chance, half a fight | 5 ms with a main character, four times that without |
| A closer look | best 3,000 | the numbers of that round fitted one by one: attacks, cancel, time on the field, the turn of each support | 0.07 s |
| Rotations | best 100 | the search from the three best rounds of the closer look, without its last steps | 4 s |
| Improving | best 30, then best 12 | the search from the found rotation; for the 12 with the last steps, which guard against rare rolls | 12 s, then 60 s |

Every number on the page is a mean of 300 fights, the same ones as on a team's page. The numbers of the first two steps are never shown: they
only compare teams.

**The main character** is on the field and deals more damage than any teammate. This is demanded in the first two steps and checked again on every
found rotation. Without it a search "for a character" gives teams where they are a support: for one of the two characters tried, the best
team had them at 15 % of the damage.

## How much is lost at every step

Measured on one real inventory (67 teammates of level 80 and more, 47,905 teams, one main character) on four threads. The teams themselves are
not kept here: the inventory is private.

- **The first step against the solved rotation:** rank correlation 0.80. The best 60 of the closer look had places up to 869 after the first
  step, so 3,000 is a margin of three times.
- **The closer look against the solved rotation:** 0.85–0.86. The best team after short searches had place 49, one of the three best
  after long ones had place 84. Of 40 teams taken at random from places 100–1500 none came within 13 % of the best. So 100 is enough
  here, but not proven to be.
- **Longer searches** add 5–15 % to most teams, up to 30 % to a few whose best rotation is far from a simple round, and change the order
  near the top. Two seeds differ by up to 6 %. That is why
  teams within 5 % are shown as about equal.
- **Fitting the artifacts** of the best teams from the inventory changed their DPS by 2 % at most, so it is not a part of the search.

## What did not work

- **Growing teams from the best pairs** is faster, but misses teams whose pairs cannot play alone, among them the best team of the second
  character tried.
- **Two lengths of the field time** in the first step: the longer one won nearly always and the shorter one doubled the time.
- **Going to the end of every short search:** the last steps take 7–10 s of a thread, more than the search itself.

## Limits

- The gear is what the characters wear. A teammate in bad gear loses to a worse one in good gear.
- Characters the simulator lacks are left out, and constellations it lacks are lowered; the page names the first ones.
- The same question for characters one does not own needs builds first: about 50 characters have one in the Base.
