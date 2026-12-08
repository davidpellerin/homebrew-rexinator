class Rexinator < Formula
  desc "Rebuild tmuxinator-style YAML layouts in the Rex terminal"
  homepage "https://github.com/davidpellerin/homebrew-rexinator"
  version "1.0.0"
  license "MIT"

  depends_on :macos

  on_macos do
    on_arm do
      url "https://github.com/davidpellerin/homebrew-rexinator/releases/download/v1.0.0/rexinator-aarch64-apple-darwin.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
    on_intel do
      url "https://github.com/davidpellerin/homebrew-rexinator/releases/download/v1.0.0/rexinator-x86_64-apple-darwin.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  def install
    bin.install "rexinator"
    pkgshare.install Dir["examples/*"]
  end

  def caveats
    <<~EOS
      rexinator drives the `rex` CLI, which ships with the Rex terminal app.
      Example layouts are in:
        #{opt_pkgshare}
    EOS
  end

  test do
    assert_match "rexinator #{version}", shell_output("#{bin}/rexinator --version")
    assert_match "usage", shell_output("#{bin}/rexinator 2>&1", 2)
  end
end
