// Disassemble a single AArch64 instruction word and print the
// parsed Inst from golang.org/x/arch/arm64/arm64asm as a pretty
// Go-syntax debug dump.
package main

import (
	"encoding/binary"
	"flag"
	"fmt"
	"os"
	"strconv"

	"github.com/kr/pretty"
	"golang.org/x/arch/arm64/arm64asm"
)

func main() {
	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "usage: %s <hex-word>\n", flag.CommandLine.Name())
	}
	flag.Parse()
	if flag.NArg() != 1 {
		flag.Usage()
		os.Exit(2)
	}

	word, err := strconv.ParseUint(flag.Arg(0), 16, 32)
	if err != nil {
		fmt.Fprintf(os.Stderr, "parse hex word: %v\n", err)
		os.Exit(2)
	}

	bytes := make([]byte, 4)
	binary.LittleEndian.PutUint32(bytes, uint32(word))

	inst, err := arm64asm.Decode(bytes)
	if err != nil {
		fmt.Fprintf(os.Stderr, "decode: %v\n", err)
		os.Exit(1)
	}

	fmt.Printf("%# v\n", pretty.Formatter(inst))
}
