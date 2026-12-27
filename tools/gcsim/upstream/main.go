// Prints every hit, every energy change and the share of HP left after every loss and gain of one fight: `ref config.txt`.
// Lives in cmd/ref of a gcsim checkout with upstream.patch applied; see compare.py.
package main

import (
	"fmt"
	"os"

	"github.com/genshinsim/gcsim/pkg/core/event"
	"github.com/genshinsim/gcsim/pkg/core/info"
	"github.com/genshinsim/gcsim/pkg/core/player/character"
	"github.com/genshinsim/gcsim/pkg/gcs/ast"
	"github.com/genshinsim/gcsim/pkg/gcs/eval"
	"github.com/genshinsim/gcsim/pkg/simulation"
	"github.com/genshinsim/gcsim/pkg/simulator"
)

func must(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
func main() {
	b, err := os.ReadFile(os.Args[1])
	must(err)
	file := ast.NewFile()
	cfg, prog, err := simulator.Parse(file, string(b))
	must(err)
	c, err := simulation.NewCore(1, false, cfg)
	must(err)
	ev, err := eval.NewEvaluator(file, prog, c)
	must(err)
	s, err := simulation.New(cfg, ev, c)
	must(err)
	c.Events.Subscribe(event.OnEnemyDamage, func(args ...any) {
		a := args[1].(*info.AttackEvent)
		fmt.Printf("%d damage %s|%s %.6f\n", c.F, c.Player.ByIndex(a.Info.ActorIndex).Base.Key.String(), a.Info.Abil, args[2].(float64))
	}, "ref")
	c.Events.Subscribe(event.OnEnergyChange, func(args ...any) {
		ch := args[0].(*character.CharWrapper)
		fmt.Printf("%d energy %s %.6f\n", c.F, ch.Base.Key.String(), args[2].(float64))
	}, "ref")
	hp := func(char int) {
		ch := c.Player.ByIndex(char)
		fmt.Printf("%d hp %s %.9f\n", c.F, ch.Base.Key.String(), ch.CurrentHPRatio())
	}
	c.Events.Subscribe(event.OnPlayerHPDrain, func(args ...any) {
		hp(args[0].(*info.DrainInfo).ActorIndex)
	}, "ref")
	c.Events.Subscribe(event.OnHeal, func(args ...any) {
		if args[2].(float64)-args[3].(float64) > 1e-8 {
			hp(args[1].(int))
		}
	}, "ref")
	r, err := s.Run()
	must(err)
	fmt.Fprintf(os.Stderr, "total %.3f frames %d\n", r.DPS*float64(r.Duration)/60, r.Duration)
}
