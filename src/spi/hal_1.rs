pub use embedded_hal_one::spi::{Error, ErrorKind, ErrorType, Mode, Phase, Polarity};

impl From<Polarity> for super::Polarity {
    fn from(p: Polarity) -> Self {
        match p {
            Polarity::IdleLow => Self::IdleLow,
            Polarity::IdleHigh => Self::IdleHigh,
        }
    }
}

impl From<Phase> for super::Phase {
    fn from(p: Phase) -> Self {
        match p {
            Phase::CaptureOnFirstTransition => Self::CaptureOnFirstTransition,
            Phase::CaptureOnSecondTransition => Self::CaptureOnSecondTransition,
        }
    }
}

impl From<Mode> for super::Mode {
    fn from(m: Mode) -> Self {
        Self {
            polarity: m.polarity.into(),
            phase: m.phase.into(),
        }
    }
}

impl Error for super::Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Self::Overrun => ErrorKind::Overrun,
            Self::ModeFault => ErrorKind::ModeFault,
            Self::Crc => ErrorKind::Other,
        }
    }
}

impl<SPI, PINS, TRANSFER_MODE> ErrorType for super::Spi<SPI, PINS, TRANSFER_MODE> {
    type Error = super::Error;
}

mod nb {
    use super::super::{Error, Instance, Spi, TransferModeBidi, TransferModeNormal};
    use embedded_hal_one::spi::nb::FullDuplex;

    macro_rules! modes {
        ($($transfer_mode:ident => $word:ident),+ $(,)*) => {
            $(
                impl<SPI, PINS> FullDuplex<$word> for Spi<SPI, PINS, $transfer_mode>
                where
                    SPI: Instance,
                {
                    fn read(&mut self) -> nb::Result<$word, Error> {
                        self.check_read()
                    }
                    fn write(&mut self, byte: $word) -> nb::Result<(), Error> {
                        self.check_send(byte)
                    }
                }
            )+
        }
    }
    modes! (
        TransferModeNormal => u8,
//        TransferModeNormal => u16,
        TransferModeBidi => u8,
//        TransferModeBidi => u16,
    );

//    impl<SPI, PINS> FullDuplex<u8> for Spi<SPI, PINS, TransferModeNormal>
//    where
//        SPI: Instance,
//    {
//        fn read(&mut self) -> nb::Result<u8, Error> {
//            self.check_read()
//        }
//
//        fn write(&mut self, byte: u8) -> nb::Result<(), Error> {
//            self.check_send(byte)
//        }
//    }

//    impl<SPI, PINS> FullDuplex<u8> for Spi<SPI, PINS, TransferModeBidi>
//    where
//        SPI: Instance,
//    {
//        fn read(&mut self) -> nb::Result<u8, Error> {
//            self.spi.cr1.modify(|_, w| w.bidioe().clear_bit());
//            self.check_read()
//        }
//
//        fn write(&mut self, byte: u8) -> nb::Result<(), Error> {
//            self.spi.cr1.modify(|_, w| w.bidioe().set_bit());
//            self.check_send(byte)
//        }
//    }
}

mod blocking {
    use super::super::{Error, Instance, Spi, TransferModeBidi, TransferModeNormal};
    use embedded_hal_one::spi::{
        blocking::{SpiBus, SpiBusWrite, SpiBusRead, SpiBusFlush},
        nb::FullDuplex,
    };

    macro_rules! modes {
        ($($transfer_mode:ty),+ $(,)*) => {
            $(
                // implementations shared by normal and bidi

                impl<SPI, PINS, W> SpiBus<W>
                    for Spi<SPI, PINS, $transfer_mode>
                where
                    Self: FullDuplex<W, Error = Error>,
                    SPI: Instance,
                    W: Default + Copy + 'static,
                {
                    fn transfer_in_place(&mut self, words: &mut [W]) -> Result<(), Self::Error> {
                        for word in words.iter_mut() {
                            nb::block!(<Self as FullDuplex<W>>::write(self, *word))?;
                            *word = nb::block!(<Self as FullDuplex<W>>::read(self))?;
                        }
            
                        Ok(())
                    }
            
                    fn transfer(&mut self, buff: &mut [W], data: &[W]) -> Result<(), Self::Error> {
                        assert_eq!(data.len(), buff.len());
            
                        for i in 0..data.len() {
                            nb::block!(<Self as FullDuplex<W>>::write(self, data[i]))?;
                            buff[i] = nb::block!(<Self as FullDuplex<W>>::read(self))?;
                        }
            
                        Ok(())
                    }
                }

               impl<SPI, PINS, W> SpiBusRead<W>
                    for Spi<SPI, PINS, $transfer_mode>
                where
                    Self: FullDuplex<W, Error = Error>,
                    SPI: Instance,
                    W: Default + Copy + 'static,
                {
                    fn read(&mut self, words: &mut [W]) -> Result<(), Self::Error> {
                        for word in words {
                            nb::block!(<Self as FullDuplex<W>>::write(self, W::default()))?;
                            *word = nb::block!(<Self as FullDuplex<W>>::read(self))?;
                        }
            
                        Ok(())
                    }
                }

                impl<SPI, PINS> SpiBusFlush for Spi<SPI, PINS, $transfer_mode>
                where
                    Self: FullDuplex<Error = Error>,
                    SPI: Instance,
                {
                    // probably erroneous implmentation!
                    fn flush(&mut self) -> Result<(), Self::Error> {
                        /*nb::block!(<Self as FullDuplex<u8>>::read(self))?;
                        Ok(())*/
                        
                        // maybe replace this by a wait on
                        for _ in 0..10000 {
                            let sr = self.spi.sr.read();
                            if sr.rxne().bit_is_clear() && sr.txe().bit_is_set() {
                                return Ok(())
                            }
                        }
//                        nb::Error::WouldBlock
                        Err(Error::ModeFault)
                        
                    }
                }

            )+
        };
    }

    modes! (
        TransferModeNormal,
        TransferModeBidi,
    );

    impl<SPI, PINS, W> SpiBusWrite<W> for Spi<SPI, PINS, TransferModeNormal>
    where
        Self: FullDuplex<W, Error = Error>,
        SPI: Instance,
        W: Default + Copy + 'static,
    {
        fn write(&mut self, words: &[W]) -> Result<(), Self::Error> {
            for word in words {
                nb::block!(<Self as FullDuplex<W>>::write(self, *word))?;
                nb::block!(<Self as FullDuplex<W>>::read(self))?;
            }

            Ok(())
        }
    }

    impl<SPI, PINS, W> SpiBusWrite<W> for Spi<SPI, PINS, TransferModeBidi>
    where
        Self: FullDuplex<W, Error = Error>,
        SPI: Instance,
        W: Default + Copy + 'static,
    {
        fn write(&mut self, words: &[W]) -> Result<(), Self::Error> {
            for word in words {
                nb::block!(<Self as FullDuplex<W>>::write(self, *word))?;
            }

            Ok(())
        }
    }

//    impl<SPI, PINS, W: Copy> SpiBusWrite<W> for Spi<SPI, PINS, TransferModeNormal>
//    where
//        Self: FullDuplex<W, Error = Error>,
//        SPI: Instance,
//    {
//        fn write<WI>(&mut self, words: WI) -> Result<(), Self::Error>
//        where
//            WI: IntoIterator<Item = W>,
//        {
//            for word in words.into_iter() {
//                nb::block!(<Self as FullDuplex<W>>::write(self, word))?;
//                nb::block!(<Self as FullDuplex<W>>::read(self))?;
//            }
//
//            Ok(())
//        }
//    }
//
//    impl<SPI, PINS, W: Copy> SpiBusWrite<W> for Spi<SPI, PINS, TransferModeBidi>
//    where
//        Self: FullDuplex<W, Error = Error>,
//        SPI: Instance,
//    {
//        fn write<WI>(&mut self, words: WI) -> Result<(), Self::Error>
//        where
//            WI: IntoIterator<Item = W>,
//        {
//            for word in words.into_iter() {
//                nb::block!(<Self as FullDuplex<W>>::write(self, word))?;
//            }
//
//            Ok(())
//        }
//    }

}
