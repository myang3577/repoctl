package main

import "testing"

func TestGreeting(t *testing.T) {
	t.Parallel()

	if got, want := greeting(), "hello\n"; got != want {
		t.Errorf("got %q, want %q", got, want)
	}
}
