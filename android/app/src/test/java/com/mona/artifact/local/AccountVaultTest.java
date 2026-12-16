package com.mona.artifact.local;

import java.io.File;
import java.io.IOException;
import java.io.RandomAccessFile;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class AccountVaultTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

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
