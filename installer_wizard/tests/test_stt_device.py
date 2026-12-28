import unittest
from unittest import mock

from agenti.ear import stt_device


class SttDeviceTest(unittest.TestCase):
    def test_auto_without_gpu_uses_cpu(self):
        with mock.patch.object(stt_device, "gpu_usable", return_value=False), mock.patch.dict("os.environ", {}, clear=False):
            self.assertEqual(stt_device.choose(), ("cpu", "int8"))

    def test_auto_with_gpu_uses_cuda(self):
        with mock.patch.object(stt_device, "gpu_usable", return_value=True), mock.patch.dict("os.environ", {"NUXIVA_STT_DEVICE": "auto"}):
            self.assertEqual(stt_device.choose()[0], "cuda")

    def test_forced_cpu_wins(self):
        with mock.patch.object(stt_device, "gpu_usable", return_value=True), mock.patch.dict("os.environ", {"NUXIVA_STT_DEVICE": "cpu"}):
            self.assertEqual(stt_device.choose()[0], "cpu")

    def test_gpu_load_error_falls_back_to_cpu(self):
        calls = []

        def factory(name, **kwargs):
            calls.append(kwargs["device"])
            if kwargs["device"] == "cuda":
                raise RuntimeError("no cuda")
            return "model"

        with mock.patch.object(stt_device, "choose", return_value=("cuda", "int8_float16")):
            self.assertEqual(stt_device.build(factory, "base", 4, "/tmp"), "model")
        self.assertEqual(calls, ["cuda", "cpu"])


if __name__ == "__main__":
    unittest.main()
