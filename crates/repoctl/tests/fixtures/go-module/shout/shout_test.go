package shout_test

import (
	"testing"

	"example.com/fixture/shout"
)

func TestUpper(t *testing.T) {
	t.Parallel()

	if got := shout.Upper("a"); got != "A" {
		t.Errorf("got %q, want %q", got, "A")
	}
}
