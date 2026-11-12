package greeting_test

import (
	"errors"
	"testing"

	greeting "example.com/fixture"
)

func TestGreet(t *testing.T) {
	t.Parallel()

	got, err := greeting.Greet("go")
	if err != nil {
		t.Fatalf("unexpected error: %v", err)
	}

	if want := "HELLO, GO"; got != want {
		t.Errorf("got %q, want %q", got, want)
	}
}

func TestGreetEmptyName(t *testing.T) {
	t.Parallel()

	_, err := greeting.Greet("")
	if !errors.Is(err, greeting.ErrEmptyName) {
		t.Errorf("got %v, want %v", err, greeting.ErrEmptyName)
	}
}
