BIN := specgen-ir-go

$(BIN): main.go go.mod go.sum
	go build -o $@ .

clean:
	$(RM) $(BIN)

.PHONY: clean
