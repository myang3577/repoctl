// Command fixture prints a greeting.
package main

import "os"

// greeting returns the text that the program prints.
func greeting() string {
	return "hello\n"
}

func main() {
	_, _ = os.Stdout.WriteString(greeting())
}
