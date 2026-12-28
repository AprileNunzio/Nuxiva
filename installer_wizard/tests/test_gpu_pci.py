import os
import tempfile
import unittest
from unittest import mock

from backend import gpu_pci


def make_device(root, name, klass, vendor, device, driver):
    path = os.path.join(root, name)
    os.makedirs(path)
    for key, value in (("class", klass), ("vendor", vendor), ("device", device)):
        with open(os.path.join(path, key), "w", encoding="utf-8") as handle:
            handle.write(value + "\n")
    if driver:
        target = os.path.join(root, "drivers", driver)
        os.makedirs(target, exist_ok=True)
        os.symlink(target, os.path.join(path, "driver"))


class GpuPciTest(unittest.TestCase):
    def scan(self, driver):
        with tempfile.TemporaryDirectory() as root:
            make_device(root, "dev_gpu", "0x030000", "0x10de", "0x128b", driver)
            make_device(root, "dev_audio", "0x040300", "0x8086", "0xa170", "snd_hda_intel")
            with mock.patch.object(gpu_pci, "PCI_ROOT", root):
                return gpu_pci.pci_gpus(), gpu_pci.discrete_without_driver()

    def test_nouveau_is_present_without_driver(self):
        gpus, missing = self.scan("nouveau")
        self.assertEqual(len(gpus), 1)
        self.assertEqual(missing["state"], "driver_missing")
        self.assertEqual(missing["vendor"], "NVIDIA")

    def test_proprietary_driver_is_ready(self):
        _, missing = self.scan("nvidia")
        self.assertIsNone(missing)

    def test_no_driver_bound(self):
        _, missing = self.scan("")
        self.assertEqual(missing["state"], "driver_missing")


if __name__ == "__main__":
    unittest.main()
