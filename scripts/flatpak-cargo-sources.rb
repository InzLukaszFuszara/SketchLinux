# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Writes the flatpak-builder sources that vendor every crate of Cargo.lock for the offline
# Flatpak build (ROADMAP §5.7): one archive per crate from crates.io with the checksum the lock
# file pins, its .cargo-checksum.json, and a Cargo config that replaces crates.io with the
# vendored copies. Needs only Ruby's standard library.
# Usage: ruby scripts/flatpak-cargo-sources.rb [Cargo.lock] [-o packaging/flatpak/cargo-sources.json]
#
# Only crates from crates.io are supported; a git or other registry dependency stops the
# script with an error rather than produce a build that fails offline.
require "json"

module FlatpakCargoSources
  CRATES_IO = ["registry+https://github.com/rust-lang/crates.io-index", "sparse+https://index.crates.io/"].freeze
  VENDOR_DIR = "cargo/vendor".freeze
  CONFIG = <<~TOML.freeze
    [source.vendored-sources]
    directory = "#{VENDOR_DIR}"

    [source.crates-io]
    replace-with = "vendored-sources"
  TOML

  class Error < StandardError; end

  module_function

  # The [[package]] tables of a Cargo.lock (format 3 or 4) as hashes of their string keys.
  def packages(lock)
    version = lock[/^version = (\d+)$/, 1].to_i
    raise Error, "Cargo.lock format #{version} is not supported (need 3 or 4)" if version < 3

    lock.split(/^\[\[package\]\]\n/).drop(1).map do |table|
      table.scan(/^(\w+) = "([^"]*)"$/).to_h
    end
  end

  # The flatpak-builder sources for the crates of a Cargo.lock.
  def sources(lock)
    crates = packages(lock).select { _1["source"] }.map { crate_sources(_1) }
    crates.flatten + [{ "type" => "inline", "contents" => CONFIG, "dest" => "cargo",
                        "dest-filename" => "config.toml" }]
  end

  def crate_sources(pkg)
    name, version, checksum = pkg.values_at("name", "version", "checksum")
    unless CRATES_IO.include?(pkg["source"])
      raise Error, "#{name} #{version} comes from #{pkg["source"]}: only crates.io is supported"
    end
    raise Error, "#{name} #{version} has no checksum in Cargo.lock" unless checksum&.match?(/\A\h{64}\z/)

    dest = "#{VENDOR_DIR}/#{name}-#{version}"
    [
      { "type" => "archive", "archive-type" => "tar-gzip",
        "url" => "https://static.crates.io/crates/#{name}/#{name}-#{version}.crate",
        "sha256" => checksum, "dest" => dest },
      { "type" => "inline", "contents" => JSON.generate({ "package" => checksum, "files" => {} }),
        "dest" => dest, "dest-filename" => ".cargo-checksum.json" }
    ]
  end
end

if $PROGRAM_NAME == __FILE__
  args = ARGV.dup
  out = (i = args.index("-o")) ? args.slice!(i, 2).last : nil
  lock = args.first || File.expand_path("../Cargo.lock", __dir__)
  begin
    json = JSON.pretty_generate(FlatpakCargoSources.sources(File.read(lock)))
  rescue FlatpakCargoSources::Error => e
    abort "#{lock}: #{e.message}"
  end
  out ? File.write(out, "#{json}\n") : puts(json)
end
