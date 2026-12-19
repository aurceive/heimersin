"""Builds edge.json: hand-written configs for the corner cases of gcsl.

    python make_edge.py > edge.json

Each case is a program or description fragment added to a valid base config, or a whole config
(prefix "!"). The reference parse is made by gcsim: gcsimref parse edge.json > edge-gcsim.jsonl.
"""
import json
import sys

BASE = """xiangling char lvl=90/90 cons=6 talent=9,9,9;
xiangling add weapon="thecatch" refine=5 lvl=90/90;
xiangling add set="emblemofseveredfate" count=4;
xiangling add stats hp=4780 atk=311 er=0.518 pyro%=0.466 cr=0.311;
target lvl=100 resist=0.1;
energy every interval=480,720 amount=1;
active xiangling;
"""

CASES = [
    # constant folding
    "let x = 1 + 2 + y;",
    "let x = y + 1 + 2;",
    "let x = -0.0; let y = -(0.0); let z = -0;",
    "let x = 1/0;",
    "let x = 1.0/0;",
    "let x = 1/0.0; let y = -1/0.0; let z = 0.0/0.0;",
    "let x = 7/2; let y = -7/2; let z = 7.0/2; let w = 7 * 0.5;",
    'let s = "a\\"b"; let t = !"x"; let u = !0; let v = !0.0;',
    'let u = "a" + "b";',
    'let u = -"a";',
    'let u = "a" == "a";',
    "let x = 9223372036854775807 + 1; let y = 0 - 9223372036854775807 - 1;",
    "let x = 99999999999999999999;",
    "let x = 1 < 2 && 3 >= 3 || 0; let y = 1 > 2 || 2 <= 1; let z = 1 == 1.0; let w = 1 != 2;",
    "let x = 2 * (3 + 4) - -5; let y = 2 - 3 - 4; let z = 2 / 3 * 3;",
    "let x = !1 == 0; let y = -2 * 3; let z = -f(1); let w = !.a.b;",
    "let x = .5 + 1.;",
    "let x = 1 + y * 0 + 2 * 3;",
    # functions and types
    "fn f(a, b number, c map) number { return a + b; } print(f(1, 2, [k=1]));",
    'fn g(cb fn(number, string) number) { return cb(1, "x"); }',
    "fn g2(cb fn() map, d fn(fn(number)) string) map { return cb(); }",
    "let h = fn(x) { return x; };",
    "fn bad(a, a) {}",
    "fn nocomma(a b) {}",
    "fn nocomma2(a number b number) { return a; }",
    "fn trailing(a,) {}",
    'let x string = "s"; let y map = []; let z fn(number) = fn(a) { return a; };',
    "let x bogus = 1;",
    "f()(1)(2, 3);",
    # control flow
    "if .xiangling.burst.ready { xiangling burst; } else if x { xiangling skill; } else { wait(10); }",
    "if x { } else xiangling skill;",
    "if 1 {} else {}",
    "if x xiangling skill;",
    "switch x { case 1: xiangling skill; fallthrough; case 2: break; default: wait(1); }",
    "switch { case x > 1: wait(1); default: case 3: wait(2); }",
    "switch x { case 1 wait(1); }",
    "switch x { foo: wait(1); }",
    "while 1 { break; }",
    "for { continue; }",
    "for let i = 0; i < 3; i = i + 1 { }",
    "for i = 0; i < 3 { }",
    "for x < 3; { }",
    "for x < 3 { }",
    "for let i number = 0; i < 3; i = i + 1 { wait(1); }",
    "return 1;",
    "return;",
    "{ let a = 1; { wait(a); } }",
    # actions
    "xiangling skill[a=1, b=2.5]:2, attack:0, burst;",
    "xq attack[travel=.a.b + 1], skill;",
    "xiangling skill,;",
    "xiangling skill,;;",
    "xiangling skill:2.5;",
    "xiangling skill attack;",
    "xiangling skill, 1;",
    "xiangling;",
    "skill;",
    "{ xiangling; }",
    "{ xiangling skill; xq burst; }",
    "switch 1 { case 1: xiangling; }",
    # lexing
    "let x = 1; // comment\n# comment\nlet y = 2;",
    "let x=1;let y=x-1;",
    "let z = .a .b;",
    "let m = [a=1, a=2];",
    "let m = [a=1,];",
    "let m = [pyro=1];",
    "let m = [f = fn(x) { return x; }, n = [a = 1], e = []];",
    "let 1x = 2;",
    "let привет = 1;",
    "let x = a <> b;",
    'print("a\\\\n", "\\t");',
    "let x = 1 | 2;",
    "let x = 1 & 2;",
    "let count = 1;",
    "a = b = c;",
    "pyro;",
    "let x = y# c\n;",
    "let x = .;",
    "let x = 1 .5;",
    'let s = "abc',
    "let x = (1 + 2;",
    "let x = (1 + 2));",
    "{",
    "}",
    "@",
    # description rows
    "options iteration=10 duration=95 swap_delay=12 frame_defaults=human hitlag=false defhalt=false debug=true mode=sl ignore_burst_energy=true workers=4;",
    "options attack_delay=1 charge_delay=2 skill_delay=3 burst_delay=4 jump_delay=5 dash_delay=6 aim_delay=7;",
    "options foo=1;",
    "options frame_defaults=robot;",
    "options iteration=1.5;",
    "target lvl=100 type=dummy;",
    "target lvl=100 type=icewindsuite[hp_mult=3.75] pos=0,2.4;",
    "target lvl=95 pos=1,-2 particle_threshold=100 type=ruingrader[particles=0, foo=1] pyro=0.5;",
    "target lvl=95 pos=1,-2 particle_threshold=100 type=ruingrader pyro=0.5;",
    "target pyro=0.5 lvl=100 type=ruingrader resist=0.2;",
    "target type=dummy;",
    "target lvl=100 type=nosuchmonster;",
    "target lvl=100 hp=1000 resist=0.1 pyro=-0.2 freeze_resist=0.5 particle_element=pyro particle_drop_count=2 radius=2;",
    "target lvl=100 resist=0.1*2 geo=-0.1 none=0.3;",
    "target lvl=100 atk=1;",
    "target lvl=100 radius=-1;",
    "target lvl=100 foo=1;",
    "target lvl=100 hp=0;",
    "hurt every interval=60,120 amount=100,200 element=pyro;",
    "hurt once interval=30 amount=1,2;",
    "hurt;",
    "hurt every amount=1;",
    "hurt once element=1;",
    "energy once interval=100 amount=2;",
    "energy;",
    "energy every interval=100;",
    "energy sometimes;",
    "xiangling char lvl=80/90 cons=4 talent=6,9,9 foo=3 +params=[a=1.5, b=2, c=1+2];",
    "xiangling char lvl=90/80;",
    "xiangling char lvl=90/90 talent=9,9;",
    "xiangling char +params=[a=x];",
    "xiangling char +foo=1;",
    'xiangling add weapon="thecatch" refine=5;',
    'xiangling add weapon="thecatch" lvl=90/90;',
    'xiangling add weapon="catch" refine=1 lvl=80/90 +params=[stacks=2];',
    'xiangling add weapon="nosuchweapon" refine=1 lvl=90/90;',
    'xiangling add set="noblesseoblige" count=2 +params=[x=1]; xiangling add set="noblesseoblige" count=3;',
    'xiangling add set="noblesse" count=2 foo=1;',
    "xiangling add stats atk%=0.1*2 label=foo; xiangling add stats atk%=0.05 cr=-0.01 label=foo;",
    "xiangling add stats swirl-pyro%=0.1 melt%=0.2; xiangling add stats melt%=0.05;",
    "xiangling add stats atk%=0.1 label=count;",
    "xiangling add stats random rarity=5 sand=atk% goblet=pyro% circlet=cr;",
    "xiangling add stats atk=1 random sand=er goblet=phys% circlet=heal;",
    "xiangling add stats random sand=atk% goblet=pyro% circlet=er;",
    "xiangling add stats random rarity=4 sand=atk% goblet=pyro% circlet=cr;",
    "xiangling add stats random sand=atk% goblet=pyro%;",
    "xiangling add foo;",
    "xiangling foo;",
    "active xiangling",
    "active pyro;",
    'bennett char lvl=90/90 cons=6 talent=9,9,9; bennett add set="noblesseoblige" count=4; bennett add set="emblemofseveredfate" count=2;',
    # whole configs
    "!" + BASE.replace("active xiangling;", ""),
    "!" + BASE.replace("active xiangling;", "active bennett;"),
    "!" + BASE.replace("target lvl=100 resist=0.1;", ""),
    "!" + "".join(f"{c} char lvl=90/90 cons=0 talent=9,9,9;\n" for c in ["xiangling", "bennett", "xingqiu", "sucrose", "fischl"]) + "target lvl=100;\nactive bennett;",
    "!",
    "!active xiangling; xiangling char lvl=1/20; target lvl=1;",
    "!target lvl=100 type=dummy; target lvl=100 hp=0 type=icewindsuite; xiangling char; active xiangling;",
]

entries = []
for i, c in enumerate(CASES):
    cfg = c[1:] if c.startswith("!") else BASE + c + "\n"
    entries.append({"_id": f"edge{i:03d}", "config": cfg})
json.dump(entries, sys.stdout, ensure_ascii=False, indent=1)
sys.stdout.write("\n")
