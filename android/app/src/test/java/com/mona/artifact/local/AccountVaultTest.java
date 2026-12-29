package com.mona.artifact.local;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.io.Reader;
import java.util.Arrays;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class AccountVaultTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    private static InputStream synthetic(int size, int value) {
        return new InputStream() {
            int remaining = size;
            @Override public int read() { return remaining-- > 0 ? value : -1; }
            @Override public int read(byte[] buffer, int offset, int length) {
                assertTrue("bounded copy", length <= 65536);
                if (remaining <= 0) return -1;
                int count = Math.min(length, remaining);
                Arrays.fill(buffer, offset, offset + count, (byte) value);
                remaining -= count;
                return count;
            }
        };
    }

    private static void assertContents(Reader source, int size, char value) throws IOException {
        try (Reader input = source) {
            char[] buffer = new char[16384];
            int count, total = 0;
            while ((count = input.read(buffer)) >= 0) {
                for (int i = 0; i < count; i++) if (buffer[i] != value) fail("Unexpected character at " + (total + i));
                total += count;
            }
            assertEquals(size, total);
        }
    }

    @Test public void largeRecoveryStreamsBothFilesAndLeavesPreviousCopyReadable() throws Exception {
        File dir = temp.newFolder();
        AccountVault vault = new AccountVault(dir);
        int size = 28_131_678;
        String first = vault.commit("", synthetic(size, 'a'), null, false, false);
        String next = vault.commit(first, synthetic(size * 2, 'b'), synthetic(size * 2, 'c'), true, false);
        AccountVault reopened = new AccountVault(dir);
        assertContents(reopened.openBackup(next), size * 2, 'b');
        assertContents(reopened.openDatabase(next), size * 2, 'c');
        assertContents(reopened.openPreviousBackup(), size, 'a');
        assertThrows(IOException.class, () -> reopened.commit(next, synthetic(size, 'x'),
            new InputStream() { @Override public int read() throws IOException { throw new IOException("interrupted"); } },
            false, false));
        assertEquals(next, reopened.head());
        assertContents(reopened.openDatabase(next), size * 2, 'c');
    }

    @Test public void displacedBackupSurvivesRotationAndStaleWrites() throws Exception {
        File dir = temp.newFolder();
        AccountVault vault = new AccountVault(dir);
        String first = vault.commit("", "baseline", null, false);
        String prior = vault.commit(first, "previous", null, false);
        assertFalse(vault.hasRetained(prior));
        String head = vault.commit(prior, "current", null, false, true);
        assertThrows(IOException.class, () -> vault.commit(prior, "stale", null, false, true));
        for (int i = 0; i < 4; i++) head = vault.commit(head, "new-" + i, null, false);
        AccountVault reopened = new AccountVault(dir);
        assertTrue(reopened.hasRetained(head));
        assertEquals("previous", reopened.retainedBackup());
        assertEquals("new-3", reopened.latest().backup);
        assertEquals("previous", reopened.backup(prior));
        reopened.commit(head, "another", null, false, true);
        assertEquals("new-3", reopened.retainedBackup());
    }

    @Test public void backupDamageKeepsCurrentDatabaseAndEarlierExportReadable() throws Exception {
        File dir = temp.newFolder();
        AccountVault vault = new AccountVault(dir);
        String first = vault.commit("", "original", null, false);
        String saved = vault.commit(first, "copy", "independent", true);
        try (RandomAccessFile file = new RandomAccessFile(new File(dir, saved + "/backup"), "rw")) {
            file.setLength(8);
        }
        assertThrows(IOException.class, vault::latest);
        assertEquals("independent", vault.database(saved));
        assertEquals("original", vault.previousBackup());
        assertEquals(saved, vault.head());
    }

    @Test public void truncatedRecoveryDatabaseDoesNotDestroyBackupOrAdvanceHead() throws Exception {
        File dir = temp.newFolder();
        AccountVault vault = new AccountVault(dir);
        String first = vault.commit("", "original", null, false);
        String saved = vault.commit(first, "recoverable", "independent", true);
        try (RandomAccessFile file = new RandomAccessFile(new File(dir, saved + "/database"), "rw")) {
            file.setLength(8);
        }
        assertThrows(IOException.class, vault::latest);
        assertEquals(saved, vault.head());
        assertEquals("recoverable", vault.backup(saved));
        assertEquals("original", vault.previous().backup);
    }

    @Test public void rotatesOnlyCommittedBackupsAndNeverReplacesARecoverySource() throws Exception {
        File dir = temp.newFolder();
        AccountVault vault = new AccountVault(dir);
        assertNull(vault.latest());
        String first = vault.commit("", "one", null, false);
        String second = vault.commit(first, "two", null, false);
        assertThrows(IOException.class, () -> vault.commit(first, "stale", null, false));
        assertEquals("two", new AccountVault(dir).latest().backup);
        assertEquals("one", vault.previous().backup);
        String recovered = vault.commit(second, "merged", "fresh database", true);
        assertEquals("fresh database", vault.latest().database);
        assertThrows(IOException.class, () -> vault.commit(recovered, "old client", null, false));
        String fourth = vault.commit(recovered, "four", "next", false);
        vault.commit(fourth, "five", "last", false);
        assertEquals("four", vault.previous().backup);
        assertEquals("two", vault.read(second).backup);
        assertEquals("last", new AccountVault(dir).latest().database);
    }
}
