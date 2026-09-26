// Export the BPF conformance suite's tests as JSON Lines.
//
// Usage: conformance-export <output> <test.data>...

#include <algorithm>
#include <bit>
#include <cctype>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <filesystem>
#include <format>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <ranges>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <bpf_conformance_core/bpf_test_parser.h>

static_assert(sizeof(ebpf_inst) == sizeof(std::uint64_t),
              "an instruction is one 64-bit word");
static_assert(std::endian::native == std::endian::little,
              "a word is the instruction's bytes read little-endian");

namespace {

// Encode an instruction as a little-endian 64-bit word.
std::uint64_t instruction_word(const ebpf_inst &inst) {
  std::uint64_t value;
  std::memcpy(&value, &inst, sizeof value);
  return value;
}

// Write a JSON array of values rendered by format.
template <std::ranges::input_range Values, typename Format>
void write_json_array(std::ostream &out, const Values &values, Format format) {
  out << '[';
  std::string_view separator;
  for (const auto &value : values) {
    out << separator << format(value);
    separator = ",";
  }
  out << ']';
}

// An exported conformance test.
struct Test {
  std::string name;
  std::vector<std::uint64_t> program;
  std::vector<std::uint8_t> memory;
  std::uint64_t result;

  // Read a BPF conformance test from a data file.
  static Test parse(const std::filesystem::path &data_file) {
    // Parse the test file using the BPF conformance suite's parser.
    auto [memory, result, error, instructions] = parse_test_file(data_file);

    // Reject unhandled test cases.
    if (instructions.empty()) {
      throw std::runtime_error("no instructions");
    }
    if (!error.empty()) {
      throw std::runtime_error("expects an error: " + error);
    }

    // Name the test after its path.
    std::string name = data_file.stem().string();
    if (!std::ranges::all_of(name,
                             [](unsigned char c) { return std::isprint(c); })) {
      throw std::runtime_error(
          "name holds a character other than printable ASCII");
    }

    // Encode each instruction as a 64-bit word.
    std::vector<std::uint64_t> program;
    program.reserve(instructions.size());
    std::ranges::transform(instructions, std::back_inserter(program),
                           instruction_word);

    return {.name = std::move(name),
            .program = std::move(program),
            .memory = std::move(memory),
            .result = result};
  }

  // Write the test as a JSON object on one line.
  void write_json(std::ostream &out) const {
    out << '{';

    // Name of the test.
    out << R"("name":)" << std::quoted(name);

    // Program instructions as hexadecimal strings.
    out << R"(,"program":)";
    write_json_array(out, program, [](std::uint64_t word) {
      return std::format(R"("{:#018x}")", word);
    });

    // Memory as an array of bytes.
    out << R"(,"memory":)";
    write_json_array(out, memory,
                     [](std::uint8_t byte) { return unsigned{byte}; });

    // Result as a hexadecimal string.
    out << R"(,"result":)" << std::format(R"("{:#x}")", result);

    out << '}';
  }
};

// Export the named test files to output as JSON Lines.
void export_tests(const std::filesystem::path &output_path,
                  std::span<const std::filesystem::path> test_paths) {
  std::ofstream out(output_path);
  if (!out) {
    throw std::runtime_error("open " + output_path.string() + ": failed");
  }
  for (const auto &test_path : test_paths) {
    try {
      const auto test = Test::parse(test_path);
      test.write_json(out);
      out << '\n';
    } catch (const std::exception &e) {
      throw std::runtime_error(test_path.string() + ": " + e.what());
    }
  }

  // Check the file was written.
  out.close();
  if (!out) {
    throw std::runtime_error("write " + output_path.string() + ": failed");
  }
}

} // namespace

int main(int argc, char **argv) {
  // Read command-line arguments.
  if (argc < 3) {
    std::cerr << "usage: conformance-export <output> <test.data>...\n";
    return 2;
  }
  const std::filesystem::path output_path = argv[1];
  const std::vector<std::filesystem::path> test_paths(argv + 2, argv + argc);

  // Export the tests to the specified output path.
  try {
    export_tests(output_path, test_paths);
  } catch (const std::exception &e) {
    std::cerr << "conformance-export: " << e.what() << "\n";
    return EXIT_FAILURE;
  }
  return EXIT_SUCCESS;
}
