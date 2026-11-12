// Package greeting builds greetings.
package greeting

import (
	"errors"

	"example.com/fixture/shout"
)

// ErrEmptyName reports a greeting for an empty name.
var ErrEmptyName = errors.New("empty name")

// Greet returns a greeting for name.
func Greet(name string) (string, error) {
	if name == "" {
		return "", ErrEmptyName
	}

	return shout.Upper("hello, " + name), nil
}
