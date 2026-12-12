# Formula for the NotKRhero/tap Homebrew tap.
#
# Put this file at Formula/reconledger.rb in a public repo named homebrew-tap.
# Then users install it with:
#
#   brew install NotKRhero/tap/reconledger
#
# Before you publish it, build the release, then fill in the four sha256 lines.
# For each file, download it and run: shasum -a 256 <file>
# The repo and the release must be public, or this download fails for users.
class Reconledger < Formula
  desc "Encrypted recon notebook for bug bounty hunting and pentesting"
  homepage "https://github.com/NotKRhero/reconledger"
  version "0.4.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/NotKRhero/reconledger/releases/download/v#{version}/rl-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AARCH64_APPLE"
    end
    on_intel do
      url "https://github.com/NotKRhero/reconledger/releases/download/v#{version}/rl-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_X86_64_APPLE"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/NotKRhero/reconledger/releases/download/v#{version}/rl-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_AARCH64_LINUX"
    end
    on_intel do
      url "https://github.com/NotKRhero/reconledger/releases/download/v#{version}/rl-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_X86_64_LINUX"
    end
  end

  def install
    bin.install "rl", "rl-tui"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/rl --version")
  end
end
