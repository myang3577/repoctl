// Package shout changes the case of text.
package shout

import "strings"

// Upper returns text in upper case.
func Upper(text string) string {
	return strings.ToUpper(text)
}
