#nullable enable
using System;

namespace Somelib;

/// <summary>
/// If <c>FFIError</c> is an opaque error that borrows from an opaque
/// parameter or the receiver, that source handle is held by <c>Inner</c>'s
/// managed lifetime edge rather than by this exception class.
/// </summary>
public class FFIErrorException : Exception
{
    public FFIError Inner { get; }

    public FFIErrorException(FFIError inner) : this(inner, null)
    {
    }

    public FFIErrorException(FFIError inner, Exception? innerException) : base(
        $"FFIError: {inner}",
        innerException
    )
    {
        Inner = inner;
    }
}