package com.mona.artifact.local;

import java.io.*;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.*;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Private generations. Publishing never edits the source database or a committed file. */
final class AccountVault {
    private final File root;
    AccountVault(File root) { this.root = root; }

    static final class Snapshot {
        final String version, backup, database;
        Snapshot(String version, String backup, String database) {
            this.version = version;
            this.backup = backup;
            this.database = database;
        }
    }

    private static MessageDigest sha256() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException e) { throw new AssertionError(e); }
    }

    private static void write(File file, String text) throws IOException {
        byte[] bytes = text.getBytes(UTF_8);
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(sha256().digest(bytes));
            out.write(bytes);
            out.getFD().sync();
        }
    }

    private static String load(File file) throws IOException {
        long size = file.length() - 32;
        if (size <= 0 || size > Integer.MAX_VALUE) throw new IOException("Invalid snapshot length");
        byte[] digest = new byte[32], data = new byte[(int) size];
        try (DataInputStream input = new DataInputStream(new FileInputStream(file))) {
            input.readFully(digest);
            input.readFully(data);
            if (input.read() != -1 || !MessageDigest.isEqual(digest, sha256().digest(data)))
                throw new IOException("Snapshot checksum mismatch");
        }
        return new String(data, UTF_8);
    }

    private List<String> versions() throws IOException {
        if (!root.isDirectory() && !root.mkdirs() && !root.isDirectory()) throw new IOException("Cannot open private backup directory");
        String[] list = root.list((dir, name) -> name.matches("[0-9]{19}-(web|[a-f0-9]{32})"));
        if (list == null) throw new IOException("Cannot list backups");
        Arrays.sort(list, Collections.reverseOrder());
        return Arrays.asList(list);
    }

    Snapshot read(String version) throws IOException {
        return new Snapshot(version, backup(version), database(version));
    }

    String database(String version) throws IOException {
        if (!versions().contains(version)) throw new IOException("Unknown database");
        return version.endsWith("-web") ? null : load(new File(root, version + "/database"));
    }

    String previousBackup() throws IOException {
        List<String> names = versions();
        return names.size() < 2 ? null : backup(names.get(1));
    }

    Snapshot latest() throws IOException {
        List<String> names = versions();
        return names.isEmpty() ? null : read(names.get(0));
    }

    Snapshot previous() throws IOException {
        List<String> names = versions();
        return names.size() < 2 ? null : read(names.get(1));
    }

    String head() throws IOException {
        List<String> names = versions();
        return names.isEmpty() ? "" : names.get(0);
    }

    String backup(String version) throws IOException {
        if (!versions().contains(version)) throw new IOException("Unknown backup");
        return load(new File(root, version + "/backup"));
    }

    // One active writer per process. A stale WebView must not advance a newer generation.
    String commit(String expected, String backup, String database, boolean recover) throws IOException {
        synchronized (AccountVault.class) {
            List<String> names = versions();
            String head = names.isEmpty() ? "" : names.get(0);
            if (!head.equals(expected)) throw new IOException("Stale backup generation");
            String lineage = recover ? UUID.randomUUID().toString().replace("-", "")
                : head.isEmpty() ? "web" : head.substring(20);
            if (lineage.equals("web") != (database == null)) throw new IOException("Unexpected database");
            long next = head.isEmpty() ? 1 : Long.parseLong(head.substring(0, 19)) + 1;
            String version = String.format(Locale.ROOT, "%019d-%s", next, lineage);
            File stage = new File(root, ".pending-" + UUID.randomUUID());
            if (!stage.mkdir()) throw new IOException("Cannot stage backup");
            try {
                write(new File(stage, "backup"), backup);
                if (database != null) write(new File(stage, "database"), database);
                File target = new File(root, version);
                if (target.exists() || !stage.renameTo(target)) throw new IOException("Cannot publish backup");
            } finally {
                if (stage.exists()) discard(stage);
            }
            // Pin the initial baseline, plus the latest two generations of each database.
            List<String> same = new ArrayList<>();
            for (String name : names) if (name.endsWith("-" + lineage)) same.add(name);
            for (int i = 1; i + 1 < same.size(); i++) discard(new File(root, same.get(i)));
            return version;
        }
    }

    private static void discard(File directory) {
        for (String name : new String[]{"database", "backup"}) {
            File file = new File(directory, name);
            if (file.exists() && !file.delete()) System.err.println("AccountVault: could not retire " + file.getName());
        }
        if (!directory.delete()) System.err.println("AccountVault: could not retire generation");
    }
}
