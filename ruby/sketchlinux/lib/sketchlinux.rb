# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "sketchlinux/version"
require_relative "sketchlinux/errors"
require_relative "sketchlinux/client"
require_relative "sketchlinux/document"
require_relative "sketchlinux/model"
require_relative "sketchlinux/view"
require_relative "sketchlinux/native"

# Ruby API of SketchLinux.
module SketchLinux
  class << self
    # @return [Client, nil]
    attr_reader :client

    # Starts (or replaces) the connection to a program instance.
    def connect(command: [ENV.fetch("SKETCHLINUX_BIN", "sketchlinux")])
      disconnect
      @client = Client.new(command)
    end

    def disconnect
      @client&.close
      @client = nil
    end

    # Program and protocol version.
    def version = rpc("version")

    # Discards the document and starts a new one; optionally switches the UI language.
    def reset!(locale: nil)
      rpc("reset", locale ? { locale: locale } : nil)
    end

    # @return [Document]
    def active_document = Document.new(client!)

    # Opens a `.skl` file as the active document; returns it. Files from a newer SketchLinux
    # raise {ApiError} with a localised message.
    def open(path)
      rpc("document.open", { path: path.to_s })
      active_document
    end

    # Upgrades a `.skl` file to the current format (`sketchlinux --migrate in [out]`).
    def migrate(input, output = nil) = rpc("document.migrate", { input: input.to_s, output: output&.to_s }.compact)

    # Translates an English message id into the program's current language.
    def t(message_id) = rpc("i18n.translate", { message_id: message_id })

    private

    def client! = @client or raise ConnectionError, "call SketchLinux.connect first"

    def rpc(method, params = nil) = client!.call(method, params)
  end
end
