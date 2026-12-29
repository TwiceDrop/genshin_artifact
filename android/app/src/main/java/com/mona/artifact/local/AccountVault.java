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

    private static InputStream bytes(String text) {
        return new ByteArrayInputStream(text.getBytes(UTF_8));
    }

    private static void write(File file, InputStream input) throws IOException {
        MessageDigest digest = sha256();
        byte[] buffer = new byte[32768];
        try (RandomAccessFile out = new RandomAccessFile(file, "rw")) {
            out.seek(32);
            int count;
            while ((count = input.read(buffer)) != -1) {
                digest.update(buffer, 0, count);
                out.write(buffer, 0, count);
            }
            if (out.getFilePointer() == 32) throw new IOException("Empty snapshot: " + file.getName());
            out.seek(0);
            out.write(digest.digest());
            out.getFD().sync();
        }
    }

    // Check the existing SHA-256 prefix before offering a file to the WebView.
    // Keep that descriptor open across chunks, even if a later commit rotates it.
    private static Reader openVerified(File file) throws IOException {
        long size = file.length() - 32;
        if (size <= 0 || size > Integer.MAX_VALUE) throw new IOException("Invalid snapshot length");
        FileInputStream input = new FileInputStream(file);
        try {
            byte[] expected = new byte[32], buffer = new byte[32768];
            new DataInputStream(input).readFully(expected);
            MessageDigest digest = sha256();
            int count;
            while ((count = input.read(buffer)) != -1) {
                size -= count;
                digest.update(buffer, 0, count);
            }
            if (size != 0 || !MessageDigest.isEqual(expected, digest.digest()))
                throw new IOException("Snapshot checksum mismatch");
            input.getChannel().position(32);
            return new InputStreamReader(input, UTF_8);
        } catch (IOException e) {
            input.close();
            throw e;
        }
    }

    private static String load(Reader reader) throws IOException {
        if (reader == null) return null;
        try (Reader in = reader) {
            StringBuilder text = new StringBuilder();
            char[] buffer = new char[8192];
            int count;
            while ((count = in.read(buffer)) != -1) text.append(buffer, 0, count);
            return text.toString();
        }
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
        return load(openDatabase(version));
    }

    Reader openDatabase(String version) throws IOException {
        if (!versions().contains(version)) throw new IOException("Unknown database");
        return version.endsWith("-web") ? null : openVerified(new File(root, version + "/database"));
    }

    String previousBackup() throws IOException {
        return load(openPreviousBackup());
    }

    Reader openPreviousBackup() throws IOException {
        List<String> names = versions();
        return names.size() < 2 ? null : openBackup(names.get(1));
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
        return load(openBackup(version));
    }

    Reader openBackup(String version) throws IOException {
        if (!versions().contains(version)) throw new IOException("Unknown backup");
        return openVerified(new File(root, version + "/backup"));
    }

    // Pin one existing generation with the same atomic rename as the new head.
    // Only its identifier is copied on subsequent saves, never the inventory.
    private String retainedVersion(String head) throws IOException {
        File marker = new File(new File(root, head), "retained");
        return marker.exists() ? load(openVerified(marker)) : null;
    }

    boolean hasRetained(String head) {
        return new File(new File(root, head), "retained").isFile();
    }

    String retainedBackup() throws IOException {
        return load(openRetainedBackup());
    }

    Reader openRetainedBackup() throws IOException {
        synchronized (AccountVault.class) {
            return openBackup(retainedVersion(head()));
        }
    }

    // One active writer per process. A stale WebView must not advance a newer generation.
    String commit(String expected, String backup, String database, boolean recover) throws IOException {
        return commit(expected, backup, database, recover, false);
    }

    String commit(String expected, String backup, String database, boolean recover, boolean retainPrevious) throws IOException {
        return commit(expected, bytes(backup), database == null ? null : bytes(database), recover, retainPrevious);
    }

    String commit(String expected, InputStream backup, InputStream database, boolean recover, boolean retainPrevious) throws IOException {
        synchronized (AccountVault.class) {
            List<String> names = versions();
            String head = names.isEmpty() ? "" : names.get(0);
            if (!head.equals(expected)) throw new IOException("Stale backup generation");
            String retained = retainPrevious ? head : retainedVersion(head);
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
                if (retained != null) write(new File(stage, "retained"), bytes(retained));
                File target = new File(root, version);
                if (target.exists() || !stage.renameTo(target)) throw new IOException("Cannot publish backup");
            } finally {
                if (stage.exists()) discard(stage);
            }
            // Pin the initial baseline, plus the latest two generations of each database.
            List<String> same = new ArrayList<>();
            for (String name : names) if (name.endsWith("-" + lineage)) same.add(name);
            for (int i = 1; i + 1 < same.size(); i++) {
                if (!same.get(i).equals(retained)) discard(new File(root, same.get(i)));
            }
            return version;
        }
    }

    private static void discard(File directory) {
        for (String name : new String[]{"database", "backup", "retained"}) {
            File file = new File(directory, name);
            if (file.exists() && !file.delete()) System.err.println("AccountVault: could not retire " + file.getName());
        }
        if (!directory.delete()) System.err.println("AccountVault: could not retire generation");
    }
}
