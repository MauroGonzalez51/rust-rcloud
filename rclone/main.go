// The C archive rcloud links with the `embedded` feature: rclone's RPC entry
// points, as upstream librclone exports them, plus rclone's own command line,
// so `rcloud rclone ...` runs any rclone command in-process.
package main

/*
#include <stdlib.h>

struct RcloneRPCResult {
	char*	Output;
	int	Status;
};
*/
import "C"

import (
	"os"
	"unsafe"

	"github.com/rclone/rclone/cmd"
	"github.com/rclone/rclone/librclone/librclone"

	_ "github.com/rclone/rclone/backend/all"   // import all backends
	_ "github.com/rclone/rclone/cmd/all"       // import all commands
	_ "github.com/rclone/rclone/fs/operations" // import operations/* rc commands
	_ "github.com/rclone/rclone/fs/sync"       // import sync/*
	_ "github.com/rclone/rclone/lib/plugin"    // import plugins
)

//export RcloneInitialize
func RcloneInitialize() {
	librclone.Initialize()
}

//export RcloneFinalize
func RcloneFinalize() {
	librclone.Finalize()
}

//export RcloneRPC
func RcloneRPC(method *C.char, input *C.char) (result C.struct_RcloneRPCResult) { //nolint:golint
	output, status := librclone.RPC(C.GoString(method), C.GoString(input))
	result.Output = C.CString(output)
	result.Status = C.int(status)
	return result
}

//export RcloneFreeString
func RcloneFreeString(str *C.char) {
	C.free(unsafe.Pointer(str))
}

// RcloneMain runs the rclone command line with `argv` (without the program
// name), as the `rclone` binary would. rclone usually ends the process itself
// with its exit code; when a command returns instead, so does this.
//
//export RcloneMain
func RcloneMain(argc C.int, argv **C.char) {
	args := []string{"rclone"}
	for _, arg := range unsafe.Slice(argv, int(argc)) {
		args = append(args, C.GoString(arg))
	}

	os.Args = args
	cmd.Main()
}

func main() {}
