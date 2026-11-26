// Match an opened Rust source path using the host's current document snapshot.
async function isRustFile(host) {
  return (await host.documentExtension()) === "rs";
}

/** Match the metadata declaration generated in the conventional cargo-fuzz manifest. */
const cargoFuzzMetadata = /^[ \t]*\[package\.metadata\][ \t]*(?:#[^\r\n]*)?\r?\n(?:[ \t]*(?:#[^\r\n]*)?\r?\n)*[ \t]*cargo-fuzz[ \t]*=[ \t]*true[ \t]*(?:#[^\r\n]*)?$/m;

export default {
  /** Present syntax highlighting, folding and outline for Rust source files. */
  document: isRustFile,

  /** Start semantic indexing at Cargo roots, skipping generated cargo-fuzz crash artifacts. */
  complete: async host => {
    if (await host.exists("Cargo.toml")) {
      const fuzz = await host.readFile("fuzz/Cargo.toml", { limit: 8 * 1024 }).catch(() => null);
      return {
        active: true,
        startLanguageServer: true,
        excludeDirs: fuzz?.complete && cargoFuzzMetadata.test(fuzz.text) ? ["fuzz/artifacts"] : [],
      };
    }
    if (await isRustFile(host)) {
      return true;
    }

    // Keep Cargo project information available when a nested manifest is open.
    const path = await host.documentPath();
    return path !== null && /(?:^|[\\/\\\\])Cargo\.toml$/i.test(path);
  },

  /** Expose rustfmt for Rust source files, including projects with default rustfmt settings. */
  format: isRustFile,
};
