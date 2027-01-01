import numpy as np
import pytest
import somelib


def test_strided_array_is_rejected():
    data = np.arange(8.0)
    grid = np.arange(6.0).reshape(3, 2)

    for array in [data[::2], data[1::3], data[::-1], grid[:, 1]]:
        with pytest.raises(TypeError):
            somelib.Float64Vec.new(array)
        assert list(somelib.Float64Vec.new(array.copy()).asSlice) == list(array)


def test_array_without_gaps_is_accepted():
    data = np.arange(8.0)

    for array in [data, data[2:5], data[:0], data[:1:-1][:1], data.reshape(2, 4)[1]]:
        assert list(somelib.Float64Vec.new(array).asSlice) == list(array)
