class Rexinator < Formula
  desc "Rebuild tmuxinator-style YAML layouts in the Rex terminal"
  homepage "https://github.com/davidpellerin/homebrew-rexinator"
  url "https://github.com/davidpellerin/homebrew-rexinator/releases/download/v1.0.0/rexinator-aarch64-apple-darwin.tar.gz"
  version "1.0.0"
  sha256 "6654a31d8f0fadba0b74840196f96deb02e612cc8f3f0439b3630280357166c9"
  license "MIT"

  depends_on arch: :arm64
  depends_on :macos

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
